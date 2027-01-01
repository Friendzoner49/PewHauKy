//! Vẽ khung hình YUV bằng OpenGL, khỏi đổi sang RGB trên CPU.
use crate::ff::*;
use crate::player::Pic;
use eframe::glow::{self, HasContext};
use std::sync::Arc;

#[derive(Default)]
pub struct YuvGl { prog: Option<glow::Program>, vao: Option<glow::VertexArray>, tex: [Option<glow::Texture>; 3], last: usize, kind: i32, sc: Option<Scaler>, m601: bool, full: bool, scale: f32, wide: Option<crate::mau::Wide>, lut: Option<glow::Texture>, lut_of: Option<crate::mau::Wide>, dims: [(i32, i32, u32); 3] }

const VS: &str = "out vec2 v; void main(){ vec2 p=vec2(float(gl_VertexID&1),float((gl_VertexID>>1)&1)); v=vec2(p.x,1.0-p.y); gl_Position=vec4(p*2.0-1.0,0.0,1.0);} ";
const FS: &str = "in vec2 v; out vec4 o; uniform sampler2D a,b,c; uniform int k,m,full,tr,wide; uniform float s; uniform sampler3D l;
void main(){ vec2 t= (tr&1)!=0 ? v.yx : v; if((tr&2)!=0) t.x=1.0-t.x; if((tr&4)!=0) t.y=1.0-t.y;
 float y=texture(a,t).r*s; vec2 q= k==0 ? texture(b,t).rg*s : vec2(texture(b,t).r,texture(c,t).r)*s;
 if(wide!=0){ if(full!=0){ y=(y*219.0+16.0)/255.0; q=((q*255.0-128.0)*224.0/255.0+128.0)/255.0; }
  vec3 i=vec3(y,q)*1020.0/1024.0; o=vec4(texture(l,(i*vec3(64.0,32.0,32.0)+0.5)/vec3(65.0,33.0,33.0)).rgb,1.0); return; }
 if(full==0){ y=(y-16.0/255.0)*255.0/219.0; q=(q-128.0/255.0)*255.0/224.0; } else q-=128.0/255.0;
 vec3 r= m==1 ? vec3(y+1.402*q.y, y-0.344136*q.x-0.714136*q.y, y+1.772*q.x) : vec3(y+1.5748*q.y, y-0.187324*q.x-0.468124*q.y, y+1.8556*q.x);
 o=vec4(clamp(r,0.0,1.0),1.0); }";

impl YuvGl {
    unsafe fn init(&mut self, gl: &glow::Context) -> Result<(), String> {
        let p = gl.create_program()?;
        let head = if cfg!(target_arch = "wasm32") { "#version 300 es\nprecision highp float;\n" } else { "#version 140\n" };
        for (t, s) in [(glow::VERTEX_SHADER, VS), (glow::FRAGMENT_SHADER, FS)] {
            let sh = gl.create_shader(t)?;
            gl.shader_source(sh, &format!("{head}{s}"));
            gl.compile_shader(sh);
            if !gl.get_shader_compile_status(sh) { return Err(gl.get_shader_info_log(sh)); }
            gl.attach_shader(p, sh);
        }
        gl.link_program(p);
        if !gl.get_program_link_status(p) { return Err(gl.get_program_info_log(p)); }
        self.prog = Some(p);
        self.vao = Some(gl.create_vertex_array()?);
        for t in &mut self.tex {
            let x = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(x));
            for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE)] { gl.tex_parameter_i32(glow::TEXTURE_2D, k, v as i32); }
            *t = Some(x);
        }
        let x = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_3D, Some(x));
        for (k, v) in [(glow::TEXTURE_MIN_FILTER, glow::LINEAR), (glow::TEXTURE_MAG_FILTER, glow::LINEAR), (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE), (glow::TEXTURE_WRAP_R, glow::CLAMP_TO_EDGE)] { gl.tex_parameter_i32(glow::TEXTURE_3D, k, v as i32); }
        self.lut = Some(x);
        Ok(())
    }
    unsafe fn upload(&mut self, gl: &glow::Context, f: &Frame) {
        use AVPixelFormat as P;
        let conv;
        let mut f = f;
        let known = [P::AV_PIX_FMT_NV12, P::AV_PIX_FMT_P010LE, P::AV_PIX_FMT_YUV420P, P::AV_PIX_FMT_YUVJ420P, P::AV_PIX_FMT_YUV420P10LE];
        self.m601 = matrix_of(f) == 5;
        self.full = (*f.0).color_range == AVColorRange::AVCOL_RANGE_JPEG;
        self.wide = crate::mau::wide_of(f);
        if let Some(k) = self.wide.filter(|k| self.lut_of != Some(*k)) {
            use crate::mau::{NC, NY};
            let t = crate::mau::lut(k);
            let d = std::slice::from_raw_parts(t.rgb.as_ptr() as *const u8, t.rgb.len() * 8);
            gl.bind_texture(glow::TEXTURE_3D, self.lut);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_image_3d(glow::TEXTURE_3D, 0, glow::RGBA16 as i32, NY as i32, NC as i32, NC as i32, 0, glow::RGBA, glow::UNSIGNED_SHORT, glow::PixelUnpackData::Slice(Some(d)));
            self.lut_of = Some(k);
        }
        if !known.contains(&f.fmt()) {
            let Ok(mut o) = Frame::video(P::AV_PIX_FMT_YUV420P, f.w() as i32, f.h() as i32) else { return };
            let c = if self.wide.is_some() { 9 } else if self.m601 { 5 } else { 1 };
            if self.sc.get_or_insert_with(Scaler::new).run(f, &mut o, SWS_BILINEAR, c, c).is_err() { return; }
            self.full = false;
            conv = o;
            f = &conv;
        }
        let (w, h) = (f.w(), f.h());
        let (cw, ch) = (w.div_ceil(2), h.div_ceil(2));
        let ten = f.fmt() == P::AV_PIX_FMT_P010LE || f.fmt() == P::AV_PIX_FMT_YUV420P10LE;
        let semi = f.fmt() == P::AV_PIX_FMT_NV12 || f.fmt() == P::AV_PIX_FMT_P010LE;
        self.kind = if semi { 0 } else { 1 };
        self.scale = if f.fmt() == P::AV_PIX_FMT_YUV420P10LE { 65535.0 / 1020.0 } else if ten { 65535.0 / 65280.0 } else { 1.0 };
        let (r, rg, ty, b) = if ten { (glow::R16, glow::RG16, glow::UNSIGNED_SHORT, 2) } else { (glow::R8, glow::RG8, glow::UNSIGNED_BYTE, 1) };
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        let planes: &[(usize, usize, usize, u32, u32, usize)] = if semi { &[(0, w, h, r, glow::RED, b), (1, cw, ch, rg, glow::RG, b * 2)] } else { &[(0, w, h, r, glow::RED, b), (1, cw, ch, r, glow::RED, b), (2, cw, ch, r, glow::RED, b)] };
        for &(p, pw, ph, int, fmt, bpp) in planes {
            gl.bind_texture(glow::TEXTURE_2D, self.tex[p]);
            gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, (f.stride(p) / bpp) as i32);
            let n = f.stride(p) * (ph - 1) + pw * bpp;
            let d = std::slice::from_raw_parts((*f.0).data[p], n);
            let key = (pw as i32, ph as i32, int);
            if self.dims[p] != key {
                gl.tex_image_2d(glow::TEXTURE_2D, 0, int as i32, pw as i32, ph as i32, 0, fmt, ty, glow::PixelUnpackData::Slice(Some(d)));
                self.dims[p] = key;
            } else {
                gl.tex_sub_image_2d(glow::TEXTURE_2D, 0, 0, 0, pw as i32, ph as i32, fmt, ty, glow::PixelUnpackData::Slice(Some(d)));
            }
        }
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 0);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
    }
    pub fn paint(&mut self, gl: &glow::Context, pic: &Arc<Pic>) {
        unsafe {
            if self.prog.is_none() {
                if let Err(e) = self.init(gl) { crate::util::log(&format!("GL: {e}")); return; }
            }
            let id = Arc::as_ptr(pic) as usize ^ pic.us as usize;
            if id != self.last { self.upload(gl, &pic.frame); self.last = id; }
            let p = self.prog.unwrap();
            gl.disable(glow::BLEND);
            gl.use_program(Some(p));
            gl.bind_vertex_array(self.vao);
            for (i, n) in ["a", "b", "c"].iter().enumerate() {
                gl.active_texture(glow::TEXTURE0 + i as u32);
                gl.bind_texture(glow::TEXTURE_2D, self.tex[i]);
                gl.uniform_1_i32(gl.get_uniform_location(p, n).as_ref(), i as i32);
            }
            gl.active_texture(glow::TEXTURE3);
            gl.bind_texture(glow::TEXTURE_3D, self.lut);
            gl.uniform_1_i32(gl.get_uniform_location(p, "l").as_ref(), 3);
            gl.uniform_1_i32(gl.get_uniform_location(p, "tr").as_ref(), pic.turn as i32);
            gl.uniform_1_i32(gl.get_uniform_location(p, "wide").as_ref(), self.wide.is_some() as i32);
            gl.uniform_1_i32(gl.get_uniform_location(p, "k").as_ref(), self.kind);
            gl.uniform_1_i32(gl.get_uniform_location(p, "m").as_ref(), self.m601 as i32);
            gl.uniform_1_i32(gl.get_uniform_location(p, "full").as_ref(), self.full as i32);
            gl.uniform_1_f32(gl.get_uniform_location(p, "s").as_ref(), self.scale);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
            gl.active_texture(glow::TEXTURE0);
            gl.bind_vertex_array(None);
            gl.enable(glow::BLEND);
        }
    }
}
