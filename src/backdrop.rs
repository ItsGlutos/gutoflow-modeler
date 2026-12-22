// SPDX-License-Identifier: MIT
//! Lightweight backdrop blur used while dragging elements over the palette.
//!
//! egui's painter has no backdrop filter. On the real desktop window we read
//! the small palette region already rendered this frame, apply a fast box blur
//! (the existing `image` dependency) and draw the result back through a tiny
//! OpenGL callback. Headless tests simply never create this helper and use the
//! opaque frosted fallback painted by the overlay.

use eframe::egui::{self, PaintCallbackInfo, Rect, Shape};
use eframe::egui_glow::{CallbackFn, Painter as GlowPainter};
use eframe::glow::{self, HasContext as _};
use std::sync::Arc;

const VERTEX_SHADER: &str = r#"#version 120
attribute vec2 a_pos;
attribute vec2 a_uv;
varying vec2 v_uv;
void main() {
    v_uv = a_uv;
    gl_Position = vec4(a_pos, 0.0, 1.0);
}
"#;

const FRAGMENT_SHADER: &str = r#"#version 120
uniform sampler2D u_tex;
varying vec2 v_uv;
void main() {
    gl_FragColor = texture2D(u_tex, v_uv);
}
"#;

// Two triangles covering normalized device coordinates, each vertex is (x, y,
// u, v). Texture rows come straight from glReadPixels (bottom-up), so no flip.
const QUAD: [f32; 24] = [
    -1.0, -1.0, 0.0, 0.0, 1.0, -1.0, 1.0, 0.0, 1.0, 1.0, 1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 1.0, 1.0,
    1.0, 1.0, -1.0, 1.0, 0.0, 1.0,
];

pub struct BackdropBlur {
    gl: Arc<glow::Context>,
    program: glow::Program,
    texture: glow::Texture,
    vertex_array: glow::VertexArray,
    vertex_buffer: glow::Buffer,
    sampler: Option<glow::UniformLocation>,
}

impl BackdropBlur {
    pub fn new(gl: Arc<glow::Context>) -> Result<Self, String> {
        // SAFETY: every GL object is created, configured and later deleted on
        // the same shared context that eframe uses for painting this window.
        unsafe {
            let vertex = compile_shader(&gl, glow::VERTEX_SHADER, VERTEX_SHADER)?;
            let fragment = compile_shader(&gl, glow::FRAGMENT_SHADER, FRAGMENT_SHADER)?;
            let program = gl.create_program()?;
            gl.attach_shader(program, vertex);
            gl.attach_shader(program, fragment);
            gl.bind_attrib_location(program, 0, "a_pos");
            gl.bind_attrib_location(program, 1, "a_uv");
            gl.link_program(program);
            gl.detach_shader(program, vertex);
            gl.detach_shader(program, fragment);
            gl.delete_shader(vertex);
            gl.delete_shader(fragment);
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(log);
            }
            let sampler = gl.get_uniform_location(program, "u_tex");
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            gl.bind_texture(glow::TEXTURE_2D, None);

            let vertex_buffer = gl.create_buffer()?;
            let vertex_array = gl.create_vertex_array()?;
            gl.bind_vertex_array(Some(vertex_array));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vertex_buffer));
            let bytes = std::slice::from_raw_parts(
                QUAD.as_ptr().cast::<u8>(),
                std::mem::size_of_val(&QUAD),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STATIC_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 16, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, 16, 8);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);

            Ok(Self {
                gl,
                program,
                texture,
                vertex_array,
                vertex_buffer,
                sampler,
            })
        }
    }

    /// Builds a paint callback that replaces the pixels under `rect` by a
    /// softly blurred copy of themselves. `sigma` is measured in egui points.
    pub fn shape(self: &Arc<Self>, rect: Rect, sigma: f32) -> Shape {
        let this = Arc::clone(self);
        let callback = CallbackFn::new(move |info, painter| {
            this.paint(info, painter, sigma);
        });
        Shape::Callback(egui::PaintCallback {
            rect,
            callback: Arc::new(callback),
        })
    }

    fn paint(&self, info: PaintCallbackInfo, painter: &GlowPainter, sigma: f32) {
        let viewport = info.viewport_in_pixels();
        let (width, height) = (viewport.width_px, viewport.height_px);
        if width <= 1 || height <= 1 || width > 8192 || height > 8192 {
            return;
        }
        let fbo = painter.intermediate_fbo();
        // SAFETY: the callback owns the active GL context for this viewport;
        // buffers are bounds-checked and all GL calls use objects created in
        // `BackdropBlur::new`.
        unsafe {
            let mut pixels = vec![0u8; width as usize * height as usize * 4];
            self.gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, fbo);
            self.gl.read_pixels(
                viewport.left_px,
                viewport.from_bottom_px,
                width,
                height,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut pixels)),
            );
            // Blur at half resolution when there is room: the linear texture
            // filter upsamples smoothly, and the cost drops by roughly 4x so a
            // live drag stays fluid even in a debug build.
            let downsample = width >= 96 && height >= 96;
            let (target_w, target_h, target_pixels, sigma_scale) = if downsample {
                let tw = width / 2;
                let th = height / 2;
                let mut small = vec![0u8; tw as usize * th as usize * 4];
                for y in 0..th {
                    for x in 0..tw {
                        let mut sum = [0u32; 4];
                        for oy in 0..2 {
                            for ox in 0..2 {
                                let src = (((y * 2 + oy) * width + x * 2 + ox) * 4) as usize;
                                for c in 0..4 {
                                    sum[c] += u32::from(pixels[src + c]);
                                }
                            }
                        }
                        let dst = ((y * tw + x) * 4) as usize;
                        for c in 0..4 {
                            small[dst + c] = (sum[c] / 4) as u8;
                        }
                    }
                }
                (tw, th, small, 0.5)
            } else {
                (width, height, pixels, 1.0)
            };
            let Some(source) =
                image::RgbaImage::from_raw(target_w as u32, target_h as u32, target_pixels)
            else {
                return;
            };
            let sigma_px = (sigma * info.pixels_per_point * sigma_scale).clamp(0.8, 8.0);
            let blurred = image::imageops::fast_blur(&source, sigma_px).into_raw();

            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                target_w,
                target_h,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&blurred)),
            );

            self.gl.use_program(Some(self.program));
            self.gl.uniform_1_i32(self.sampler.as_ref(), 0);
            self.gl.bind_vertex_array(Some(self.vertex_array));
            self.gl
                .bind_buffer(glow::ARRAY_BUFFER, Some(self.vertex_buffer));
            self.gl.draw_arrays(glow::TRIANGLES, 0, 6);
            self.gl.bind_vertex_array(None);
            self.gl.bind_buffer(glow::ARRAY_BUFFER, None);
            self.gl.bind_texture(glow::TEXTURE_2D, None);
            self.gl.use_program(None);
        }
    }
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(shader_type)?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if gl.get_shader_compile_status(shader) {
        Ok(shader)
    } else {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        Err(log)
    }
}
