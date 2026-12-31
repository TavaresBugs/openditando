//! Shared GPU compositor for Liquid Glass (`rune_fx::Fx::lens`) and mesh/gradient layers.

use rune::compose::{Compositor, DeviceKey, Frame};
use rune::render::{EffectPhase, EffectSite, KIND_EFFECT};
use rune_fx::{Fx, FxFrame, FxLayer, FxOptions, FxRenderer, FxSlot, LensParams, Rgb, Shape};
use rune_gpu::TextureFormat;

pub const FX_LENS_CLEAR: u32 = 1;
pub const FX_LENS_FROST: u32 = 2;

pub fn glass_layer(kind: u32, _data: [f32; 4], shape: Shape, t: f32) -> Option<FxLayer> {
    let fx = match kind {
        FX_LENS_CLEAR => Fx::lens(LensParams {
            bevel: 10.0,
            depth: 12.0,
            dispersion: 0.14,
            magnification: 1.04,
            frost: 0.0,
            rim: 1.25,
            shadow: 0.22,
            tint: Rgb([0.08, 0.08, 0.10]),
            tint_amount: 0.18,
            ..Default::default()
        }),
        FX_LENS_FROST => Fx::lens(LensParams {
            bevel: 10.0,
            depth: 12.0,
            dispersion: 0.10,
            magnification: 1.03,
            frost: 0.55,
            frost_sigma: 14.0,
            rim: 1.15,
            shadow: 0.20,
            tint: Rgb([0.06, 0.06, 0.075]),
            tint_amount: 0.42,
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
