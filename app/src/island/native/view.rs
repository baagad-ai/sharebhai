use phone_share::island::capsule::{self, CapsuleInput, capsule_view};
use phone_share::island::facts::IslandFacts;
use phone_share::island::input::Transfer;
use std::path::PathBuf;

use phone_share::island::modes::{IslandState, Mode, Peek};
use phone_share::island::peek::{CopyState, PeekInput, peek_view};
use phone_share::island::targets::{DraggedFiles, Look, drop_view, pick_view};
use sharebhai_glass::{Appearance, Surface};

pub struct Ambient {
    pub blink: bool,
}

pub fn capsule_input(
    facts: &IslandFacts,
    appearance: Appearance,
    ambient: &Ambient,
) -> CapsuleInput {
    CapsuleInput {
        loaded: true,
        live: true,
        sharing_on: facts.lan_enabled,
        devices: facts.devices_input(),
        show_bhai: facts.show_bhai,
        energy: facts.bhai_energy,
        reduced_motion: appearance.reduced_motion,
        blink: ambient.blink,
        moving: facts
            .transfers_input()
            .unwrap_or_default()
            .into_iter()
            .filter(Transfer::is_moving)
            .collect(),
        pending_names: facts
            .pending
            .iter()
            .map(|p| p.device_name.clone())
            .collect(),
        failed: capsule::failed_send(&facts.send_outcome_input(), &facts.feed),
        reaction: None,
        glance: None,
        notice: None,
        last: facts.feed.last().cloned(),
        public_blocked: facts.lan.public_blocked,
    }
}

pub struct ViewCtx<'a> {
    pub state: &'a IslandState,
    pub facts: &'a IslandFacts,
    pub appearance: Appearance,
    pub now: i64,
    pub dragged: &'a [PathBuf],
    pub hot: Option<&'a str>,
    pub ambient: &'a Ambient,
}

pub fn surface_for(c: &ViewCtx) -> Surface {
    let rest = || {
        Surface::Rest(capsule_view(&capsule_input(
            c.facts,
            c.appearance,
            c.ambient,
        )))
    };
    let look = Look {
        show_bhai: c.facts.show_bhai,
        energy: c.facts.bhai_energy,
        reduced_motion: c.appearance.reduced_motion,
    };
    match &c.state.mode {
        Mode::Peek => {
            let Some(peek) = c.state.peek.as_ref() else {
                return rest();
            };
            let pending = c.facts.pending_input();
            let request = match peek {
                Peek::Pair { request_id } => pending.iter().find(|p| &p.id == request_id),
                _ => None,
            };
            let item = match peek {
                Peek::Item { item_id } => c.facts.feed.iter().find(|i| i.id == *item_id),
                _ => None,
            };
            let input = PeekInput {
                peek,
                item,
                request,
                to_clipboard: c.facts.phone_clipboard_to_pc,
                receive_dir: Some(c.facts.receive_dir.as_str()),
                sending: None,
                copy: CopyState::Idle,
                error: None,
                busy: false,
                held: c.state.held,
                show_bhai: look.show_bhai,
                energy: look.energy,
                reduced_motion: look.reduced_motion,
                now: c.now,
            };
            peek_view(&input).map_or_else(rest, Surface::Peek)
        }
        Mode::Drop => {
            let files = dragged_files(c.dragged);
            Surface::Drop(drop_view(
                &c.facts.devices_input(),
                c.hot,
                files.as_ref(),
                &look,
            ))
        }
        Mode::Pick => c.facts.pick_input().map_or_else(rest, |pick| {
            Surface::Pick(pick_view(
                &pick,
                &c.facts.devices_input(),
                None,
                false,
                &look,
            ))
        }),
        _ => rest(),
    }
}

fn dragged_files(paths: &[PathBuf]) -> Option<DraggedFiles> {
    let first = paths.first()?;
    Some(DraggedFiles {
        name: first
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        more: (paths.len() - 1) as f64,
    })
}

pub fn mode_name(state: &IslandState) -> &'static str {
    use phone_share::island::modes::Mode;
    match state.mode {
        Mode::Rest => "rest",
        Mode::Peek => "peek",
        Mode::Strip => "strip",
        Mode::Panel => "panel",
        Mode::Drop => "drop",
        Mode::Pick => "pick",
        Mode::Setup => "setup",
        Mode::Opening(_) | Mode::OpeningFailed(_) | Mode::Web(_) => "web",
    }
}

#[cfg(test)]
mod tests {
    use super::super::geom::{PxRect, envelope};
    use super::super::test_support::test_core;
    use super::*;
    use phone_share::core::Core;
    use sharebhai_island_model::{Lead, Right};

    fn token(c: &Core) -> String {
        c.pair_url().split("#t=").nth(1).unwrap().to_string()
    }

    fn empty_facts() -> IslandFacts {
        test_core("view").island_facts()
    }

    fn busy_core() -> Core {
        let c = test_core("view-busy");
        let (id, _) = c.pair(&token(&c), "Pixel 8").unwrap();
        c.approve(&id).unwrap();
        let (id, _) = c.pair(&token(&c), "Galaxy S24 Ultra").unwrap();
        c.approve(&id).unwrap();
        c.pair(&token(&c), "iPhone with a long name").unwrap();
        c
    }

    fn ctx<'a>(
        state: &'a IslandState,
        facts: &'a IslandFacts,
        dragged: &'a [PathBuf],
    ) -> ViewCtx<'a> {
        ViewCtx {
            state,
            facts,
            appearance: Appearance::default(),
            now: 0,
            dragged,
            hot: None,
            ambient: &Ambient { blink: false },
        }
    }

    fn state(mode: Mode, peek: Option<Peek>) -> IslandState {
        IslandState {
            mode,
            peek,
            held: false,
            strip: Default::default(),
        }
    }

    #[test]
    fn an_empty_store_with_no_phone_rests_as_bhai_alone() {
        let facts = empty_facts();
        let s = IslandState::default();
        let Surface::Rest(view) = surface_for(&ctx(&s, &facts, &[])) else {
            panic!("rest")
        };
        assert_eq!(view.text, "");
        assert!(matches!(view.lead, Lead::Bhai { .. }));
        assert_eq!((view.right, view.phones), (Right::None, 0));
    }

    #[test]
    fn a_notice_peek_shows_its_text() {
        let facts = empty_facts();
        let s = state(
            Mode::Peek,
            Some(Peek::Notice {
                id: 1,
                text: "Kept 2 files".into(),
            }),
        );
        let Surface::Peek(view) = surface_for(&ctx(&s, &facts, &[])) else {
            panic!("peek")
        };
        assert_eq!(view.title, "Kept 2 files");
    }

    #[test]
    fn a_peek_for_a_request_that_is_gone_falls_back_to_the_capsule() {
        let facts = empty_facts();
        let s = state(
            Mode::Peek,
            Some(Peek::Pair {
                request_id: "gone".into(),
            }),
        );
        assert!(matches!(
            surface_for(&ctx(&s, &facts, &[])),
            Surface::Rest(_)
        ));
    }

    #[test]
    fn a_drop_names_the_dragged_file_and_lists_the_phones() {
        let facts = busy_core().island_facts();
        let s = state(Mode::Drop, None);
        let dragged = [
            PathBuf::from("C:/x/holiday.jpg"),
            PathBuf::from("C:/x/b.jpg"),
        ];
        let Surface::Drop(view) = surface_for(&ctx(&s, &facts, &dragged)) else {
            panic!("drop")
        };
        assert_eq!(view.title, "Drop to send");
        assert!(view.chip.is_some());
        assert!(view.targets.len() >= 2);
    }

    #[test]
    fn every_surface_the_island_draws_fits_the_envelope() {
        let core = busy_core();
        let facts = core.island_facts();
        let pair = facts
            .pending
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let mut glass = sharebhai_glass::Glass::new(Appearance::default()).expect("glass");
        let dragged = [PathBuf::from("C:/x/a-very-long-holiday-photo-name.jpg")];
        let cases = [
            state(Mode::Rest, None),
            state(Mode::Peek, Some(Peek::Pair { request_id: pair })),
            state(
                Mode::Peek,
                Some(Peek::Notice {
                    id: 1,
                    text: "Drop onto a device or Keep on shelf".into(),
                }),
            ),
            state(Mode::Drop, None),
        ];
        let pick = phone_share::island::input::PickState {
            count: 3,
            name: "an-extremely-long-quarterly-report-final-v7.zip".into(),
            folders: 2,
            errors: Some(std::collections::BTreeMap::from([(
                "Pixel 8".to_string(),
                "That phone is no longer paired.".to_string(),
            )])),
        };
        let look = Look {
            show_bhai: true,
            energy: facts.bhai_energy,
            reduced_motion: false,
        };
        let pick_surface = Surface::Pick(pick_view(
            &pick,
            &facts.devices_input(),
            Some("Could not reach the phone"),
            false,
            &look,
        ));
        for scale in [1.0, 1.5, 2.0] {
            let env = envelope(PxRect::new(0, 0, 2560, 1400), scale);
            let pick_scene = glass.layout(&pick_surface, scale);
            let (pw, ph) = pick_scene.device_size();
            assert!(
                pw as i32 <= env.width() && ph as i32 <= env.height(),
                "pick at {scale} is {pw}x{ph}, envelope {}x{}",
                env.width(),
                env.height()
            );
            for s in &cases {
                let scene = glass.layout(&surface_for(&ctx(s, &facts, &dragged)), scale);
                let (w, h) = scene.device_size();
                assert!(
                    w as i32 <= env.width() && h as i32 <= env.height(),
                    "{:?} at {scale} is {w}x{h}, envelope {}x{}",
                    s.mode,
                    env.width(),
                    env.height()
                );
            }
        }
    }

    unsafe extern "system" fn bench_proc(
        hwnd: windows::Win32::Foundation::HWND,
        msg: u32,
        wp: windows::Win32::Foundation::WPARAM,
        lp: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        // SAFETY: forwards the original arguments.
        unsafe { windows::Win32::UI::WindowsAndMessaging::DefWindowProcW(hwnd, msg, wp, lp) }
    }

    #[test]
    #[ignore = "timing run: cargo test -p sharebhai --release surface_frames -- --ignored --nocapture"]
    fn surface_frames() {
        use super::super::geom::scene_offset;
        use super::super::present::{Dib, Scene as Bits, write};
        let core = busy_core();
        let facts = core.island_facts();
        let pair = facts
            .pending
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let scale = 1.5;
        let work = super::super::window::work_area().expect("work area");
        let env = envelope(work, scale);
        let hwnd = super::super::window::create(env, Some(bench_proc), "bench").expect("window");
        let mut dib = Dib::new(env.width(), env.height()).expect("dib");
        let mut glass = sharebhai_glass::Glass::new(Appearance::default()).expect("glass");
        let dragged = [PathBuf::from("C:/x/holiday.jpg")];
        let stride = env.width() as usize;
        let bounds = dib.bounds();
        let mut touched = PxRect::default();
        let mut bitmap = sharebhai_glass::Bitmap::empty();
        let mut px: Vec<u32> = Vec::new();
        let rest = state(Mode::Rest, None);
        let peek = state(Mode::Peek, Some(Peek::Pair { request_id: pair }));
        let drop = state(Mode::Drop, None);
        let mut run = |name: &str, to: &IslandState| {
            let mut layout = Vec::new();
            let mut paint = Vec::new();
            let mut compose = Vec::new();
            let mut show = Vec::new();
            for i in 0..40 {
                let s = if i % 2 == 0 { to } else { &rest };
                let t0 = std::time::Instant::now();
                let scene = glass.layout(&surface_for(&ctx(s, &facts, &dragged)), scale);
                let t1 = std::time::Instant::now();
                glass.paint_into(&scene, &mut bitmap);
                let t2 = std::time::Instant::now();
                px.clear();
                px.extend(
                    bitmap
                        .premul_bgra
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|c| u32::from_le_bytes(*c)),
                );
                let (w, h) = (bitmap.width as i32, bitmap.height as i32);
                let ox = scene_offset(env.width(), w);
                let bits = Bits {
                    pixels: &px,
                    width: w as usize,
                    rect: PxRect::new(ox, 0, ox + w, h),
                };
                let (dirty, t) = write(dib.pixels(), stride, bounds, Some(&bits), None, touched);
                touched = t;
                let t3 = std::time::Instant::now();
                dib.show(hwnd, (env.left, env.top), dirty);
                let t4 = std::time::Instant::now();
                if i > 0 {
                    let ms = |a: std::time::Instant, b: std::time::Instant| {
                        (b - a).as_secs_f64() * 1000.0
                    };
                    layout.push(ms(t0, t1));
                    paint.push(ms(t1, t2));
                    compose.push(ms(t2, t3));
                    show.push(ms(t3, t4));
                }
            }
            let p95 = |v: &mut Vec<f64>| {
                v.sort_by(|a, b| a.total_cmp(b));
                v[v.len() * 95 / 100]
            };
            let total: Vec<f64> = (0..layout.len())
                .map(|i| layout[i] + paint[i] + compose[i] + show[i])
                .collect();
            let mut total = total;
            println!(
                "{name}: layout {:.2} paint {:.2} compose {:.2} show {:.2} total p95 {:.2} ms",
                p95(&mut layout),
                p95(&mut paint),
                p95(&mut compose),
                p95(&mut show),
                p95(&mut total)
            );
        };
        run("rest<->peek", &peek);
        run("rest<->drop", &drop);
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn QueryThreadCycleTime(thread: isize, cycles: *mut u64) -> i32;
    }

    fn cycles() -> u64 {
        let mut c = 0u64;
        // SAFETY: reads the cycle counter of the current thread (pseudo handle -2) into a local.
        unsafe {
            QueryThreadCycleTime(-2, &mut c);
        }
        c
    }

    fn spread(v: &mut [u64]) -> (u64, u64, u64) {
        v.sort_unstable();
        (v[0], v[v.len() / 2], v[v.len() * 95 / 100])
    }

    #[test]
    #[ignore = "timing run: cargo test -p sharebhai --release morph_frames -- --ignored --nocapture"]
    fn morph_frames() {
        use super::super::anim::{MORPH_MS, Morph, damage};
        use super::super::canvas::Canvas;
        let core = busy_core();
        let facts = core.island_facts();
        let pair = facts
            .pending
            .first()
            .map(|p| p.id.clone())
            .unwrap_or_default();
        let scale = 1.5;
        let mut glass = sharebhai_glass::Glass::new(Appearance::default()).expect("glass");
        let rest = state(Mode::Rest, None);
        let peek = state(Mode::Peek, Some(Peek::Pair { request_id: pair }));
        let rest_surface = surface_for(&ctx(&rest, &facts, &[]));
        let peek_surface = surface_for(&ctx(&peek, &facts, &[]));
        let rest_scene = std::rc::Rc::new(glass.layout(&rest_surface, scale));
        let peek_scene = std::rc::Rc::new(glass.layout(&peek_surface, scale));
        let rest_shape = glass.shell_shape(&rest_surface);
        let peek_shape = glass.shell_shape(&peek_surface);
        let mhz = |c: u64| c as f64 / 1e6;
        let mut canvas = Canvas::default();
        let mut run = |name: &str, big: &std::rc::Rc<sharebhai_glass::Scene>, from, to| {
            let m = Morph {
                from,
                to,
                started: 0,
            };
            for _ in 0..5 {
                canvas.paint(&mut glass, big, Some(m.shape(200))).unwrap();
            }
            let mut frames = Vec::new();
            let mut wall = Vec::new();
            for i in 0..120 {
                let at = (i % 33) * MORPH_MS / 32;
                let w0 = std::time::Instant::now();
                let c0 = cycles();
                canvas.paint(&mut glass, big, Some(m.shape(at))).unwrap();
                frames.push(cycles() - c0);
                wall.push(w0.elapsed().as_micros() as u64);
            }
            let (lo, mid, hi) = spread(&mut frames);
            let (wl, wm, wh) = spread(&mut wall);
            println!(
                "{name}: morph frame Mcycles min {:.2} median {:.2} p95 {:.2}; wall us min {wl} median {wm} p95 {wh}",
                mhz(lo),
                mhz(mid),
                mhz(hi)
            );
        };
        run("rest->peek", &peek_scene, rest_shape, peek_shape);
        run("peek->rest", &peek_scene, peek_shape, rest_shape);

        let mut switch = Vec::new();
        let mut switch_cycles = Vec::new();
        for i in 0..60 {
            let (surface, shown) = if i % 2 == 0 {
                (&peek_surface, &peek_scene)
            } else {
                (&rest_surface, &rest_scene)
            };
            let mut fresh = Canvas::default();
            let w0 = std::time::Instant::now();
            let c0 = cycles();
            let scene = std::rc::Rc::new(glass.layout(surface, scale));
            fresh.paint(&mut glass, &scene, None).unwrap();
            let spent = cycles() - c0;
            let us = w0.elapsed().as_micros() as u64;
            assert_eq!(scene.shell, shown.shell);
            if i >= 4 {
                switch.push(us);
                switch_cycles.push(spent);
            }
        }
        let (wl, wm, wh) = spread(&mut switch);
        let (cl, cm, ch) = spread(&mut switch_cycles);
        println!(
            "surface switch (layout + first paint into a new buffer): wall us min {wl} median {wm} p95 {wh}; Mcycles min {:.2} median {:.2} p95 {:.2}",
            mhz(cl),
            mhz(cm),
            mhz(ch)
        );

        let mut idle = Vec::new();
        let mut blink = (*rest_scene).clone();
        for op in &mut blink.ops {
            if let sharebhai_glass::DrawOp::Bhai { state, .. } = op {
                *state = sharebhai_island_model::BhaiState::Blink;
            }
        }
        let blink = std::rc::Rc::new(blink);
        canvas.paint(&mut glass, &rest_scene, None).unwrap();
        for i in 0..120 {
            let s = if i % 2 == 0 { &blink } else { &rest_scene };
            let c0 = cycles();
            canvas.paint(&mut glass, s, None).unwrap();
            idle.push(cycles() - c0);
        }
        let (lo, mid, hi) = spread(&mut idle);
        println!(
            "blink frame (damage repaint): Mcycles min {:.2} median {:.2} p95 {:.2}; damage {:?}",
            mhz(lo),
            mhz(mid),
            mhz(hi),
            damage(&rest_scene, &blink)
        );
    }

    #[test]
    #[ignore = "writes morph frames: SHOTS_DIR=<dir> cargo test -p sharebhai --release morph_shots -- --ignored"]
    fn morph_shots() {
        use super::super::anim::{MORPH_MS, Morph};
        use super::super::canvas::Canvas;
        let dir = PathBuf::from(std::env::var("SHOTS_DIR").expect("SHOTS_DIR"));
        std::fs::create_dir_all(&dir).expect("shots dir");
        let core = test_core("morph-shots");
        let (id, _) = core.pair(&token(&core), "Pixel 8").unwrap();
        let device = core.approve(&id).unwrap();
        let (item, _) = core
            .phone_text(&device, "Meet at the station at six".into())
            .unwrap();
        let facts = core.island_facts();
        let scale = 1.5;
        let mut glass = sharebhai_glass::Glass::new(Appearance::default()).expect("glass");
        let rest = state(Mode::Rest, None);
        let peek = state(Mode::Peek, Some(Peek::Item { item_id: item.id }));
        let rest_surface = surface_for(&ctx(&rest, &facts, &[]));
        let peek_surface = surface_for(&ctx(&peek, &facts, &[]));
        let peek_scene = std::rc::Rc::new(glass.layout(&peek_surface, scale));
        let rest_shape = glass.shell_shape(&rest_surface);
        let peek_shape = glass.shell_shape(&peek_surface);
        let mut canvas = Canvas::default();
        let mut save = |name: &str, scene: &std::rc::Rc<sharebhai_glass::Scene>, shape| {
            let p = canvas.paint(&mut glass, scene, Some(shape)).unwrap();
            let mut rgba = Vec::with_capacity(p.pixels.len() * 4);
            for px in p.pixels {
                let [b, g, r, a] = px.to_le_bytes();
                let over =
                    |c: u8| (u32::from(c) + (88 * (255 - u32::from(a))) / 255).min(255) as u8;
                rgba.extend_from_slice(&[over(r), over(g), over(b), 255]);
            }
            let file = std::fs::File::create(dir.join(name)).expect("png file");
            let mut enc = png::Encoder::new(file, p.width as u32, p.height as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            enc.write_header()
                .expect("header")
                .write_image_data(&rgba)
                .expect("data");
        };
        for pct in [25, 50, 75] {
            let at = MORPH_MS * pct / 100;
            let grow = Morph {
                from: rest_shape,
                to: peek_shape,
                started: 0,
            };
            save(
                &format!("rest-to-peek-text-{pct}.png"),
                &peek_scene,
                grow.shape(at),
            );
            let shrink = Morph {
                from: peek_shape,
                to: rest_shape,
                started: 0,
            };
            save(
                &format!("peek-text-to-rest-{pct}.png"),
                &peek_scene,
                shrink.shape(at),
            );
        }
    }

    #[test]
    #[ignore = "timing run: cargo test -p sharebhai --release blink_stages -- --ignored --nocapture"]
    fn blink_stages() {
        use super::super::anim::damage;
        use super::super::canvas::Canvas;
        use super::super::geom::scene_offset;
        use super::super::present::{Dib, Scene as Bits, write};
        let core = test_core("blink-stages");
        let (id, _) = core.pair(&token(&core), "Pixel 8").unwrap();
        core.approve(&id).unwrap();
        let mut facts = core.island_facts();
        facts.lan_enabled = true;
        for d in &mut facts.devices {
            d.connected = true;
        }
        let scale = 1.5;
        let work = super::super::window::work_area().expect("work area");
        let env = envelope(work, scale);
        let hwnd = super::super::window::create(env, Some(bench_proc), "bench").expect("window");
        let mut dib = Dib::new(env.width(), env.height()).expect("dib");
        let mut glass = sharebhai_glass::Glass::new(Appearance::default()).expect("glass");
        let mut canvas = Canvas::default();
        let rest = state(Mode::Rest, None);
        let stride = env.width() as usize;
        let bounds = dib.bounds();
        let mut touched = PxRect::default();
        let mut stages: [Vec<u64>; 6] = Default::default();
        let mut prev: Option<std::rc::Rc<sharebhai_glass::Scene>> = None;
        for i in 0..80 {
            let ambient = Ambient { blink: i % 2 == 1 };
            let c0 = cycles();
            let surface = surface_for(&ViewCtx {
                ambient: &ambient,
                ..ctx(&rest, &facts, &[])
            });
            let c1 = cycles();
            let shape = glass.shell_shape(&surface);
            let scene = std::rc::Rc::new(glass.layout(&surface, scale));
            let c2 = cycles();
            let p = canvas.paint(&mut glass, &scene, None).unwrap();
            let c3 = cycles();
            let (w, h) = (p.width as i32, p.height as i32);
            let ox = scene_offset(env.width(), w);
            let bits = Bits {
                pixels: p.pixels,
                width: w as usize,
                rect: PxRect::new(ox, 0, ox + w, h),
            };
            let (dirty, t) = write(dib.pixels(), stride, bounds, Some(&bits), None, touched);
            touched = t;
            let c4 = cycles();
            if dirty.is_some() {
                dib.show(hwnd, (env.left, env.top), dirty);
            }
            let c5 = cycles();
            let _ = shape;
            if i >= 4 {
                for (k, v) in [c1 - c0, c2 - c1, c3 - c2, c4 - c3, c5 - c4, c5 - c0]
                    .into_iter()
                    .enumerate()
                {
                    stages[k].push(v);
                }
            }
            if let Some(old) = &prev
                && i < 6
            {
                println!("damage {i}: {:?}", damage(old, &scene));
            }
            prev = Some(scene);
        }
        for (name, v) in ["surface", "layout", "paint", "compose", "show", "total"]
            .iter()
            .zip(stages.iter_mut())
        {
            let (lo, mid, hi) = spread(v);
            println!(
                "blink {name}: Mcycles min {:.2} median {:.2} p95 {:.2}",
                lo as f64 / 1e6,
                mid as f64 / 1e6,
                hi as f64 / 1e6
            );
        }
    }
}
