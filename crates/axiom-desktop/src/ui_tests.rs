//! Cross-platform visual contracts use deterministic physical bounds, not platform glyph hashes.
use crate::{
    Result,
    actions::Field,
    editor::{Editor, LOCAL},
    layout::{Font, Layout, Viewport},
    probe::Run,
    stats,
    ui::{Act, Draw, Menu, Overlay, Rect, Severity, Shell, node_id},
    window::App,
};
use axiom_core::command::{Registry, Source};
use axiom_workspace::{
    Workspace,
    runtime::{Limits, Runtime},
};
use std::time::{Duration, Instant};
use winit::{
    dpi::PhysicalSize,
    keyboard::{Key, NamedKey as K},
};

fn fixture(f: impl FnOnce(&mut App<'_, '_>) -> Result<()>) -> Result<()> {
    let registry = Registry::with_workspace()?;
    let mut w = Workspace::new(&registry, 12);
    let id = w.new_document(LOCAL, 0)?;
    let mut rt = Runtime::new(Limits::compact())?;
    let host = rt.host(&mut w, None)?;
    let e = Editor {
        host,
        id,
        start: Instant::now(),
    };
    let layout = Layout::new().map_err(|_| "fonts")?;
    let v = Viewport::new(960, 640, 1., Font::default()).map_err(|_| "size")?;
    let mut a = App::new(e, layout, v, Default::default(), true, Run::default());
    a.resize(PhysicalSize::new(960, 640), 1.);
    a.field = Some(Field::new(&registry)?);
    let result = f(&mut a);
    drop(a);
    assert!(rt.shutdown(Duration::from_secs(5))?);
    result
}
fn project(a: &mut App<'_, '_>) -> Result<()> {
    let (s, v) = a.editor.state()?;
    let f = a
        .layout
        .prepare(s, v, &mut a.view, false)
        .map_err(|_| "layout")?;
    a.shell
        .build(&mut a.layout, &a.ui, &a.editor, &f, a.loading.is_some())?;
    a.frame = Some(f);
    Ok(())
}

#[test]
fn visual_shell_and_modal_regression() -> Result<()> {
    fixture(|a| {
        a.editor.insert("hello 👩🏽‍💻\r\nمرحبا")?;
        for z in [1., 1.25, 1.5, 2., 3.] {
            let width = (640. * z) as u32;
            let height = (400. * z) as u32;
            a.resize(PhysicalSize::new(width, height), z);
            project(a)?;
            let Rect(left, top, w, h) = a.shell.editor;
            assert_eq!(left, (54. * z as f32).round());
            assert_eq!(top, (38. * z as f32).round());
            assert_eq!(w + left + (10. * z as f32).round(), width as f32);
            assert_eq!(h + top + (36. * z as f32).round(), height as f32);
            assert_eq!(a.shell.hit(left, top), Some(Act::Editor));
            assert_eq!(a.shell.hit(left - 1., top), None);
            assert!(a.shell.draws.iter().any(|op|matches!(op,Draw::Fill(Rect(_,y,_,_),color) if *color==crate::tokens::PANEL && *y==0.)));
            a.activate(Act::Close, Source::Keyboard)?;
            project(a)?;
            assert_eq!(a.shell.hit(left, top), None);
            let active = &a.shell.items[a.shell.overlay_start..];
            assert_eq!(active.len(), 3);
            assert_eq!(active[1].action, Act::Cancel);
            assert!(
                active
                    .windows(2)
                    .all(|p| p[0].rect.0 > p[1].rect.0 + p[1].rect.2)
            );
            let tree = a.shell.tree(&a.ui);
            assert_eq!(tree.focus, node_id(Act::Cancel));
            assert_eq!(tree.nodes.len(), 4);
            assert!(tree.nodes.iter().all(|(n, _)| *n != node_id(Act::Editor)));
            a.assist(node_id(Act::All), accesskit::Action::Click)?;
            a.route(Key::Character("x".into()), Some("x"))?;
            assert_eq!(
                a.editor.state()?.0.chunks().collect::<String>(),
                "hello 👩🏽‍💻\r\nمرحبا"
            );
            a.route(Key::Named(K::Tab), None)?;
            assert_eq!(a.ui.focus, Some(Act::Discard));
            a.route(Key::Named(K::Escape), None)?;
            assert!(a.ui.focus.is_none() && a.editor.dirty());
        }
        Ok(())
    })
}

#[test]
fn keyboard_and_pointer_use_current_commands() -> Result<()> {
    fixture(|a| {
        a.ui.welcome = true;
        project(a)?;
        assert!(!a.editor.dirty());
        a.route(Key::Named(K::Tab), None)?;
        assert_eq!(a.ui.focus, Some(Act::New));
        a.route(Key::Named(K::Enter), None)?;
        a.route(Key::Character("a".into()), Some("a"))?;
        project(a)?;
        a.route(Key::Named(K::F10), None)?;
        project(a)?;
        a.route(Key::Named(K::ArrowRight), None)?;
        project(a)?;
        assert!(matches!(a.ui.overlay, Some(Overlay::Popup(Menu::Edit, ..))));
        assert_eq!(a.ui.focus, Some(Act::Undo));
        a.route(Key::Named(K::Enter), None)?;
        assert!(a.editor.state()?.0.is_empty());
        project(a)?;
        a.activate(Act::Menu(Menu::Edit), Source::Pointer)?;
        project(a)?;
        let r = a
            .shell
            .items
            .iter()
            .find(|i| i.action == Act::Redo)
            .ok_or("redo")?
            .rect;
        a.motion(r.0 + 2., r.1 + 2.)?;
        a.pointer_event(false, true, true)?;
        a.pointer_event(false, true, false)?;
        assert_eq!(a.editor.state()?.0.chunks().collect::<String>(), "a");
        project(a)?;
        a.motion(a.shell.editor.0 + a.view.margin(), a.shell.editor.1 + 1.)?;
        for _ in 0..2 {
            a.pointer_event(false, true, true)?;
            a.pointer_event(false, true, false)?;
        }
        assert_eq!(
            a.editor.state()?.1.primary().selection.range(),
            axiom_core::Byte(0)..axiom_core::Byte(1)
        );
        a.ui.notify("Conflict", Severity::Error);
        a.ui.notify("Saved", Severity::Success);
        a.ui.notify("Write failed", Severity::SaveFailure);
        for _ in 0..20 {
            a.ui.notify("Conflict", Severity::Error);
        }
        assert_eq!(a.ui.notice.as_ref().map(|n| n.text), Some("Write failed"));
        a.ui.clear_notice();
        assert_eq!(a.ui.notice.as_ref().map(|n| n.text), Some("Conflict"));
        a.ui.clear_notice();
        assert!(a.ui.notice.is_none());
        Ok(())
    })
}
#[test]
fn bounded_gallery_reuses_selection_commands() -> Result<()> {
    fixture(|a| {
        a.ui.gallery = true;
        a.ui.outline.expanded = true;
        a.outline(99999);
        project(a)?;
        assert_eq!(a.ui.outline.visible(100000), 99994..100000);
        assert!(a.shell.items.len() < 16);
        a.activate(Act::Filter, Source::Keyboard)?;
        a.filter("editor.text.insert", Some("456"))?;
        project(a)?;
        assert!(a.shell.items.iter().any(|i| i.action == Act::Choose(455)));
        a.filter("editor.selection.select_all", None)?;
        a.filter("editor.text.insert", Some("日"))?;
        a.filter("editor.text.insert", Some("\n"))?;
        assert_eq!(a.shell.query, "日");
        use crate::ui::EntryMode;
        a.activate(Act::Menu(Menu::FieldMode), Source::Keyboard)?;
        project(a)?;
        a.route(Key::Named(K::ArrowDown), None)?;
        a.route(Key::Named(K::Enter), None)?;
        assert_eq!(a.ui.field_mode, EntryMode::ReadOnly);
        a.filter("editor.selection.select_all", None)?;
        a.filter("editor.text.delete", None)?;
        assert_eq!(a.shell.query, "日");
        project(a)?;
        let tree = a.shell.tree(&a.ui);
        assert!(
            tree.nodes
                .iter()
                .any(|(id, n)| *id == node_id(Act::Filter) && n.is_read_only())
        );
        a.activate(Act::Mode(EntryMode::Disabled), Source::Keyboard)?;
        project(a)?;
        assert_ne!(
            a.shell.cycle(Some(Act::Menu(Menu::FieldMode)), false),
            Some(Act::Filter)
        );
        a.assist(node_id(Act::Filter), accesskit::Action::Focus)?;
        assert_ne!(a.ui.focus, Some(Act::Filter));
        assert!(a.editor.state()?.0.is_empty());
        Ok(())
    })
}

#[test]
#[ignore = "release component timing only"]
fn ui_projection_benchmark() -> Result<()> {
    fixture(|a| {
        a.editor.insert(&"fn main() {}\n".repeat(500))?;
        project(a)?;
        let frame = a.frame.as_ref().ok_or("frame")?;
        for mode in [
            "initialize",
            "update",
            "menu",
            "modal",
            "tree",
            "focus",
            "notice",
            "progress",
            "semantics",
            "visible_text",
        ] {
            let mut ns = Vec::with_capacity(1000);
            for i in 0..1000 {
                a.ui = Default::default();
                a.shell.progress = None;
                let t = Instant::now();
                match mode {
                    "initialize" => {
                        a.shell = Shell::default();
                        a.shell.resize(960, 640, 1.)
                    }
                    "menu" => a.ui.open(Overlay::Popup(Menu::File, 80., 38.)),
                    "modal" => a.ui.open(Overlay::Confirm(Act::Close)),
                    "tree" => {
                        a.ui.gallery = true;
                        a.ui.outline.expanded = true;
                        a.ui.outline.select(i * 97, 100000)
                    }
                    "focus" => a.ui.focus = a.shell.cycle(Some(Act::Editor), i % 2 == 0),
                    "notice" => a.ui.notify("File saved", Severity::Success),
                    "progress" => a.shell.progress = Some(format!("Opening {i}")),
                    _ => a.ui.relative = i % 2 == 0,
                }
                a.shell
                    .build(&mut a.layout, &a.ui, &a.editor, frame, mode == "progress")?;
                if mode == "semantics" {
                    std::hint::black_box(a.shell.tree(&a.ui));
                } else if mode == "visible_text" {
                    let (s, set) = a.editor.state()?;
                    std::hint::black_box(a.shell.accessible(&a.ui, frame, s, set));
                }
                std::hint::black_box(&a.shell.draws);
                ns.push(t.elapsed().as_nanos() as u64)
            }
            let s = stats::summarize(&ns)?;
            println!(
                "ns\t{mode}\t{}\t{}\t{:?}\t{:?}\t{ns:?}",
                s.n, s.median, s.p95, s.p99
            )
        }
        Ok(())
    })
}

#[test]
fn drag_and_shift_preserve_unicode_anchor_and_cancel_stale_input() -> Result<()> {
    use axiom_core::Byte;
    fixture(|a| {
        let text = "a👩🏽‍💻e\u{301}b";
        a.editor.insert(text)?;
        for scale in [1., 1.25, 1.5, 2., 3.] {
            a.resize(PhysicalSize::new(1200, 800), scale);
            project(a)?;
            let xy = |i| -> Result<_> {
                let (x, y) = a
                    .frame
                    .as_ref()
                    .ok_or("frame")?
                    .point(Byte(i))
                    .ok_or("position")?;
                Ok((a.shell.editor.0 + x, a.shell.editor.1 + y + 2.))
            };
            let (x, y) = xy(text.len() - 1)?;
            let (left, _) = xy(1)?;
            a.motion(x, y)?;
            a.pointer_event(false, true, true)?;
            a.motion(left, y)?;
            a.pointer_event(false, true, false)?;
            let s = a.editor.state()?.1.primary().selection;
            assert_eq!(
                (s.anchor.byte, s.head.byte),
                (Byte(text.len() - 1), Byte(1))
            );
            a.mods = winit::keyboard::ModifiersState::SHIFT;
            a.motion(x, y)?;
            a.pointer_event(false, true, true)?;
            assert!(a.editor.state()?.1.primary().selection.range().is_empty());
            a.ui.open(Overlay::Info);
            a.motion(left, y)?;
            assert!(a.ui.selecting.is_none());
            a.ui.dismiss();
            a.mods = Default::default();
        }
        let r = a.shell.editor;
        a.motion(r.0 + 12., r.1 + 4.)?;
        a.pointer_event(false, true, true)?;
        assert!(a.ui.selecting.is_some());
        a.editor.insert("x")?;
        a.motion(r.0 + 50., r.1 + 4.)?;
        assert!(a.ui.selecting.is_none());
        assert!(a.editor.state()?.1.primary().selection.range().is_empty());
        Ok(())
    })
}

#[test]
fn field_drag_composition_replaces_selection_at_capacity() -> Result<()> {
    use winit::event::Ime;
    [false, true].into_iter().try_for_each(|rtl| {
        fixture(|a| {
            a.shell.rtl = rtl;
            a.ui.gallery = true;
            a.ui.focus = Some(Act::Filter);
            a.filter("editor.text.insert", Some(&"w".repeat(64)))?;
            a.filter("editor.selection.select_all", None)?;
            a.ime(Ime::Preedit("日".to_owned(), None))?;
            a.shell.composition.clone_from(&a.preedit);
            project(a)?;
            assert!(a.shell.ime_rect.is_some() && a.shell.field_hit.is_none());
            assert_eq!(a.shell.query.len(), 64);
            a.ime(Ime::Commit("a日b".to_owned()))?;
            a.shell.composition.clear();
            assert_eq!(a.shell.query, "a日b");
            project(a)?;
            let (row, x) = a.shell.field_hit.as_ref().ok_or("field")?;
            let (start, end) = (*x + row.x(1).ok_or("start")?, *x + row.x(4).ok_or("end")?);
            let y = a.shell.ime_rect.ok_or("ime")?.1 + 2.;
            a.motion(end, y)?;
            a.pointer_event(false, true, true)?;
            a.motion(start, y)?;
            a.pointer_event(false, true, false)?;
            assert_eq!(a.shell.head, 1);
            assert_eq!(
                a.shell.range,
                Some(axiom_core::Byte(1)..axiom_core::Byte(4))
            );
            a.ui.field_mode = crate::ui::EntryMode::ReadOnly;
            a.ime(Ime::Preedit("x".into(), None))?;
            a.ime(Ime::Commit("x".into()))?;
            assert!(a.preedit.is_empty());
            assert_eq!(a.shell.query, "a日b");
            a.ui.field_mode = crate::ui::EntryMode::Editable;
            a.route(Key::Named(K::End), None)?;
            a.mods = winit::keyboard::ModifiersState::SHIFT;
            a.route(Key::Named(K::Home), None)?;
            assert_eq!(
                a.shell.range,
                Some(axiom_core::Byte(0)..axiom_core::Byte(5))
            );
            Ok(())
        })
    })
}

#[test]
fn accessible_text_uses_whole_visible_lines_and_current_graphemes() -> Result<()> {
    use accesskit::Role;
    fixture(|a| {
        let line = "é👩🏽‍💻\r\n";
        let text = format!("{line}{}\n", "w".repeat(300));
        a.editor.insert(&text)?;
        a.activate(Act::All, Source::Keyboard)?;
        project(a)?;
        let read = |a: &App<'_, '_>| -> Result<_> {
            let (s, set) = a.editor.state()?;
            Ok(a.shell
                .accessible(&a.ui, a.frame.as_ref().ok_or("no frame")?, s, set))
        };
        let tree = read(a)?;
        let runs: Vec<_> = tree
            .nodes
            .iter()
            .filter(|(_, n)| n.role() == Role::TextRun)
            .collect();
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0].1.value(), Some(line));
        assert_eq!(runs[0].1.character_lengths(), &[2, 15, 2]);
        for (_, node) in &runs {
            let sum = |l: &[u8]| l.iter().map(|&n| usize::from(n)).sum::<usize>();
            assert_eq!(
                sum(node.character_lengths()),
                node.value().ok_or("text")?.len()
            );
            assert_eq!(sum(node.word_lengths()), node.character_lengths().len());
        }
        let selection = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == node_id(Act::Editor))
            .and_then(|(_, n)| n.text_selection())
            .ok_or("selection")?;
        assert_eq!(selection.anchor.node, runs[0].0);
        assert_eq!(selection.focus.node, runs[2].0);
        assert_eq!(selection.focus.character_index, 0);
        let hidden = |a: &App<'_, '_>| -> Result<bool> {
            Ok(read(a)?
                .nodes
                .iter()
                .all(|(_, n)| n.role() != Role::TextRun))
        };
        a.ui.open(Overlay::Info);
        project(a)?;
        assert!(hidden(a)?);
        a.ui.dismiss();
        project(a)?;
        a.editor.insert(&"x".repeat(4097))?;
        assert!(hidden(a)?);
        project(a)?;
        assert!(hidden(a)?);
        Ok(())
    })
}

#[test]
fn gallery_geometry_paging_validation_and_live_feedback() -> Result<()> {
    use accesskit::{Invalid, Live, Role};
    fixture(|a| {
        a.ui.gallery = true;
        a.ui.outline.expanded = true;
        a.ui.focus = Some(Act::Expand);
        a.route(Key::Named(K::End), None)?;
        assert_eq!(a.ui.focus, Some(Act::Choose(99999)));
        a.route(Key::Named(K::PageUp), None)?;
        assert_eq!(a.ui.focus, Some(Act::Choose(99993)));
        for scale in [1., 1.25, 1.5, 2., 3.] {
            for compact in [false, true] {
                a.ui.outline.compact = compact;
                a.resize(
                    PhysicalSize::new((390. * scale) as u32, (480. * scale) as u32),
                    scale,
                );
                project(a)?;
                let tree = a.shell.tree(&a.ui);
                assert_eq!(tree.focus, node_id(Act::Choose(99993)));
                let selected = tree
                    .nodes
                    .iter()
                    .find(|(id, _)| *id == tree.focus)
                    .ok_or("tree focus")?;
                assert_eq!(selected.1.position_in_set(), Some(99994));
                assert_eq!(selected.1.is_selected(), Some(true));
                for item in &a.shell.items {
                    let Rect(x, y, w, h) = item.rect;
                    assert!(
                        x >= 0.
                            && y >= 0.
                            && x + w <= a.shell.width as f32 + 0.5
                            && y + h <= a.shell.height as f32 + 0.5
                    );
                    assert_eq!(a.shell.hit(x + w * 0.5, y + h * 0.5), Some(item.action));
                }
            }
        }
        a.ui.focus = Some(Act::Filter);
        a.filter("editor.text.insert", Some("Құжат • документ مرحبا"))?;
        a.ui.notify("Write failed", Severity::SaveFailure);
        project(a)?;
        let tree = a.shell.tree(&a.ui);
        assert!(
            tree.nodes
                .iter()
                .any(|(id, n)| *id == node_id(Act::Filter) && n.invalid() == Some(Invalid::True))
        );
        assert!(
            tree.nodes
                .iter()
                .any(|(_, n)| n.role() == Role::Alert && n.live() == Some(Live::Assertive))
        );
        assert!(
            !a.shell
                .items
                .iter()
                .any(|item| matches!(item.action, Act::Choose(_)))
        );
        Ok(())
    })
}

#[test]
fn read_feedback_is_determinate_only_for_known_totals() -> Result<()> {
    use axiom_workspace::runtime::Progress;
    fixture(|a| {
        a.shell.progress = Some("Opening file…".into());
        for (total, done, expected) in [
            (None, 0, None),
            (Some(0), 0, None),
            (Some(2000), 501, Some(25)),
            (Some(2000), 509, Some(25)),
            (Some(2000), 2001, None),
        ] {
            let changed = a.shell.read_percent != expected;
            assert_eq!(a.shell.sample_read(Progress { done, total }), changed);
            project(a)?;
            let tree = a.shell.tree(&a.ui);
            let (_, feedback) = tree
                .nodes
                .iter()
                .find(|(_, n)| n.role() == accesskit::Role::ProgressIndicator)
                .ok_or("progress")?;
            assert_eq!(feedback.numeric_value(), expected.map(f64::from));
        }
        Ok(())
    })
}

#[test]
fn localized_actions_keep_authority_and_mirror_only_chrome() -> Result<()> {
    use crate::ui::locale::Language;
    use axiom_core::Byte;
    assert_eq!(Language::parse("de"), None);
    assert_eq!(
        [2, 11, 21, 114].map(|n| Language::Russian.cursors(n)),
        ["курсора", "курсоров", "курсор", "курсоров"]
    );
    fixture(|a| {
        a.editor.insert("Әлем مرحبا")?;
        for (code, file, save) in [
            ("ru", "Файл", "Сохранить"),
            ("kk", "Файл", "Сақтау"),
            ("en", "File", "Save"),
        ] {
            a.shell.language = Language::parse(code).ok_or("language")?;
            for rtl in [false, true] {
                a.shell.rtl = rtl;
                for z in [1., 1.25, 1.5, 2., 3.] {
                    a.resize(PhysicalSize::new((390. * z) as u32, (480. * z) as u32), z);
                    project(a)?;
                    let header: Vec<_> = a
                        .shell
                        .items
                        .iter()
                        .filter(|i| matches!(i.action, Act::Menu(_)))
                        .collect();
                    assert_eq!(header.len(), 5, "{code} {z}");
                    assert_eq!(header[0].label, file);
                    assert_eq!(header[0].rect.0 > header[1].rect.0, rtl);
                    let editor = a.shell.editor;
                    assert_eq!(editor.0, ((if rtl { 10. } else { 54. }) * z as f32).round());
                    let (x, y) = a
                        .frame
                        .as_ref()
                        .and_then(|f| f.point(Byte(0)))
                        .ok_or("text")?;
                    a.ui.last_click = None;
                    a.motion(editor.0 + x, editor.1 + y + 1.)?;
                    a.pointer_event(false, true, true)?;
                    a.pointer_event(false, true, false)?;
                    assert_eq!(a.editor.state()?.1.primary().selection.head.byte, Byte(0));
                    a.route(Key::Named(K::F10), None)?;
                    project(a)?;
                    a.route(
                        Key::Named(if rtl { K::ArrowLeft } else { K::ArrowRight }),
                        None,
                    )?;
                    assert!(matches!(a.ui.overlay, Some(Overlay::Popup(Menu::Edit, ..))));
                    a.ui.dismiss();
                    a.activate(Act::Close, Source::Keyboard)?;
                    project(a)?;
                    let tree = a.shell.tree(&a.ui);
                    assert_eq!(tree.focus, node_id(Act::Cancel));
                    assert!(
                        tree.nodes
                            .iter()
                            .any(|(id, n)| *id == node_id(Act::Save) && n.label() == Some(save))
                    );
                    for item in &a.shell.items[a.shell.overlay_start..] {
                        let Rect(x, y, w, h) = item.rect;
                        assert_eq!(a.shell.hit(x + w / 2., y + h / 2.), Some(item.action));
                        assert!(x >= 0. && x + w <= a.shell.width as f32);
                    }
                    a.route(Key::Named(K::Escape), None)?;
                    assert!(a.editor.dirty());
                }
            }
        }
        Ok(())
    })
}

#[test]
fn cyrillic_shortcuts_respect_plain_input_and_altgr() {
    use crate::window::shortcut_key;
    use winit::keyboard::{KeyCode, ModifiersState as Mods, PhysicalKey};
    let key = Key::Character("ы".into());
    let pos = PhysicalKey::Code(KeyCode::KeyS);
    let command = if cfg!(target_os = "macos") {
        Mods::SUPER
    } else {
        Mods::CONTROL
    };
    assert_eq!(
        shortcut_key(key.clone(), pos, command),
        Key::Character("s".into())
    );
    for mods in [Mods::empty(), command | Mods::ALT] {
        assert_eq!(shortcut_key(key.clone(), pos, mods), key);
    }
    let latin = Key::Character("d".into());
    assert_eq!(shortcut_key(latin.clone(), pos, command), latin);
}
