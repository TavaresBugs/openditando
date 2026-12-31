//! Shared GPU compositor for Liquid Glass (`rune_fx::Fx::lens`) and mesh/gradient layers.

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune_fx::{Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, LensParams, Shape, rgb};
use rune_gpu::TextureFormat;

pub const FX_LENS_CLEAR: u32 = 1;
pub const FX_LENS_FROST: u32 = 2;
pub const FX_LENS_TIP: u32 = 3;

pub fn glass_layer(kind: u32, _data: [f32; 4], shape: Shape, t: f32) -> Option<FxLayer> {
    let fx = match kind {
        FX_LENS_CLEAR => Fx::lens(LensParams {
            bevel: 6.0,
            depth: 3.0,
            dispersion: 0.0,
            magnification: 1.0,
            frost: 0.0,
            rim: 0.08,
            light_angle: -std::f32::consts::FRAC_PI_2,
            shadow: 0.22,
            tint: rgb(0x26262a),
            tint_amount: 0.0,
            veil: 0.18,
            ..Default::default()
        }),
        // Tuned directly against `app/ui/UiGlass.qml` + `distort.wgsl`:
        // - `rgb(0x26262a)` decodes sRGB -> linear (fixes washed-out gray tint)
        // - `veil: 0.72` matches Qt's `tintAlpha: 0.72` dark frosted body
        // - `rim: 0.06` matches Qt's soft top specular (was `0.90` = blazing neon white!)
        // - `dispersion: 0.0` & `magnification: 1.0` remove bubble warp & rainbow edge
        // - `light_angle: -PI/2` lights straight from top like Qt's `vec2(0, -1)`
        FX_LENS_FROST => Fx::lens(LensParams {
            bevel: 4.0,
            depth: 1.5,
            dispersion: 0.0,
            magnification: 1.0,
            frost: 0.90,
            frost_sigma: 14.0,
            rim: 0.055,
            light_angle: -std::f32::consts::FRAC_PI_2,
            shadow: 0.42,
            tint: rgb(0x26262a),
            tint_amount: 0.0,
            veil: 0.74,
            ..Default::default()
        }),
        FX_LENS_TIP => Fx::lens(LensParams {
            bevel: 3.5,
            depth: 1.0,
            dispersion: 0.0,
            magnification: 1.0,
            frost: 0.85,
            frost_sigma: 12.0,
            rim: 0.055,
            light_angle: -std::f32::consts::FRAC_PI_2,
            shadow: 0.34,
            tint: rgb(0x26262a),
            tint_amount: 0.0,
            veil: 0.80,
            ..Default::default()
        }),
        _ => return None,
    };
    Some(fx.on(shape).at(t))
}

struct FxCache {
    device_key: DeviceKey,
    format: TextureFormat,
    fx: FxRenderer,
    compiled_pipelines: usize,
}

#[derive(Default)]
pub struct GlassCompositor {
    fx: Option<FxCache>,
}

impl<S: 'static> Compositor<S> for GlassCompositor {
    fn animating(&self) -> bool {
        false
    }

    fn release_gpu(&mut self) {
        self.fx = None;
    }

    fn render(&mut self, f: &mut Frame<'_, S>) {
        let (device, queue, size) = (f.device, f.queue, f.size);
        let t = f.rt.t as f32;
        let mut at: Vec<u32> = Vec::new();
        let mut layers: Vec<FxLayer> = Vec::new();
        let mut placements: Vec<FxSlot> = Vec::new();

        {
            let paint = f.rt.paint_buffers_mut();
            for (n, i) in paint.instances.iter().enumerate() {
                if i.params[1] != KIND_EFFECT {
                    continue;
                }
                let kind = paint.marks.get(n).copied().unwrap_or(0) & 0xff;
                let k = i.params[3];
                let [x, y, w, h] = i.rect.map(|v| v / k);
                let r = i.radii.iter().fold(0.0f32, |a, v| a.max(v.abs())) / k;
                let Some(l) = glass_layer(kind, i.uv, Shape::rounded(x, y, w, h, r), t) else {
                    continue;
                };
                at.push(n as u32);
                layers.push(l);
                placements.push(FxSlot::default().scale(k).clip(i.clip, i.fade));
            }
        }

        if layers.is_empty() {
            let clear = f.rt.clear_color();
            f.prepare_ui();
            f.ui.draw(f.encoder, f.target, clear);
            return;
        }

        let device_key = f.device_key();
        if self
            .fx
            .as_ref()
            .is_none_or(|c| c.device_key != device_key || c.format != f.format)
        {
            self.fx = None;
            let cache = f.pipeline_cache();
            let fx = FxRenderer::with_pipeline_cache(
                device,
                f.format,
                FxOptions { dither: true },
                cache.as_ref(),
            );
            self.fx = Some(FxCache {
                device_key,
                format: f.format,
                fx,
                compiled_pipelines: 0,
            });
        }
        let entry = self.fx.as_mut().unwrap();
        let fx = &mut entry.fx;
        fx.add_format(device, f.ui.layer_format());
        fx.set_srgb_blend(f.srgb_blend());
        fx.prepare_with_encoder(
            device,
            queue,
            f.encoder,
            &FxFrame {
                viewport: [size.0, size.1],
                scale: 1.0,
                layers: &layers,
                backdrop: None,
                sources: &[],
            },
            &placements,
        );
        let clear = f.rt.clear_color();
        f.prepare_ui();
        f.ui.draw_with_backdrop(
            f.encoder,
            f.target,
            clear,
            &mut |phase, s: &EffectSite<'_>| {
                let Ok(k) = at.binary_search(&s.index) else {
                    return;
                };
                match phase {
                    EffectPhase::Backdrop(enc) => {
                        if let Some(bd) = s.backdrop {
                            fx.blur_backdrop(device, queue, enc, bd, k);
                        }
                    }
                    EffectPhase::Draw(pass) => fx.draw_layer_in(pass, s.format, s.origin, k),
                }
            },
        );
        let compiled = fx.compiled_pipeline_count();
        if compiled != entry.compiled_pipelines {
            entry.compiled_pipelines = compiled;
            f.note_pipeline_compiled();
        }
    }
}
