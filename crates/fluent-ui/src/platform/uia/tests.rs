use super::{Container, Kind, Node, Request, Snapshot, Tree};
use std::sync::Arc;
use windows::Win32::{
    Foundation::E_INVALIDARG, Graphics::Direct2D::Common::D2D_RECT_F, UI::Accessibility::*,
};
use windows_core::{Interface, Result};
fn button(id: &str) -> Node {
    Node::new(
        id.into(),
        id,
        Kind::Button,
        D2D_RECT_F::default(),
        0.,
        false,
    )
}

#[test]
#[ignore = "requires a real window on the isolated test desktop"]
fn native_window_hit_testing_maps_screen_points_to_live_controls() -> Result<()> {
    use crate::{Input, draw::rect_f, platform::tests::Window};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{WM_GETOBJECT, WM_NCDESTROY},
    };
    let window = Window::new(-31000)?;
    let h = window.0;
    super::message(h, WM_GETOBJECT, WPARAM(0), LPARAM(UiaRootObjectId as isize));
    let root: IRawElementProviderFragmentRoot = super::lookup(h).unwrap().root().into();
    let mut input = Input::<u8>::default();
    input.begin_frame(h);
    input.register(rect_f(4., 2., 16., 8.), 1, || ("Save".into(), Kind::Button));
    input.end_pass();
    input.publish(h, 144, |_| "save".into(), |_| false);

    unsafe {
        let frame = root
            .cast::<IRawElementProviderFragment>()?
            .BoundingRectangle()?;
        let child = root.ElementProviderFromPoint(frame.left + 7., frame.top + 4.)?;
        let bounds = child.BoundingRectangle()?;
        // At 150% the right edge would be 30 px. Clip it to the 24 px client.
        assert_eq!((bounds.left, bounds.top), (frame.left + 6., frame.top + 3.));
        assert_eq!((bounds.width, bounds.height), (18., 12.));
        let provider: IRawElementProviderSimple = child.cast()?;
        let invoke: IInvokeProvider = provider.GetPatternProvider(UIA_InvokePatternId)?.cast()?;
        invoke.Invoke()?;
        assert!(input.take_request(h, |_| "renamed".into()).is_none());
        invoke.Invoke()?;
        let (hit, request) = input.take_focusing_request(h, |_| "save".into()).unwrap();
        assert_eq!(
            (hit.action, request, input.focus),
            (1, Request::Activate, Some(1))
        );
        super::message(h, WM_NCDESTROY, WPARAM(0), LPARAM(0));
        assert_eq!(
            invoke.Invoke().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn native_fragment_navigation_and_range_validation() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let mut slider = button("level");
    slider.kind = Kind::Slider(0, 100, 52);
    tree.data
        .lock()
        .unwrap()
        .publish(vec![button("settings"), slider]);
    let root: IRawElementProviderFragment = tree.root().into();
    unsafe {
        let first = root.Navigate(NavigateDirection_FirstChild)?;
        let last = first.Navigate(NavigateDirection_NextSibling)?;
        let provider: IRawElementProviderSimple = last.cast()?;
        let range: IRangeValueProvider = provider
            .GetPatternProvider(UIA_RangeValuePatternId)?
            .cast()?;
        assert_eq!(
            (range.Minimum()?, range.Maximum()?, range.Value()?),
            (0., 100., 52.)
        );
        for value in [-1., 101., f64::NAN] {
            assert_eq!(range.SetValue(value).unwrap_err().code(), E_INVALIDARG);
        }
        assert_eq!(range.SmallChange()?, 1.);
        tree.data.lock().unwrap().publish(vec![button("settings")]);
        assert_eq!(
            range.SmallChange().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
        assert_eq!(
            range.Value().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}
#[test]
fn reordering_preserves_ids_but_replaced_controls_are_detached() {
    let mut s = Snapshot::default();
    s.publish(vec![button("a"), button("b")]);
    let first = s.nodes[0].id;
    s.publish(vec![button("b"), button("a")]);
    assert_eq!(first, s.nodes[1].id);
    s.publish(vec![button("b")]);
    s.publish(vec![button("a")]);
    assert_ne!(first, s.nodes[0].id);
}
#[test]
fn coalesces_frame_changes_until_events_are_consumed() {
    let mut s = Snapshot::default();
    assert!(s.publish(vec![button("a")]));
    assert!(s.previous.take().unwrap().is_empty());
    assert!(!s.publish(vec![button("a")]));
    assert!(s.publish(vec![button("a").with_help("First")]));
    assert!(!s.publish(vec![button("a").with_help("Latest")]));
    assert_eq!(s.previous.take().unwrap()[0].help, "");
    assert_eq!(s.nodes[0].help, "Latest");
    assert!(s.publish(vec![button("a").with_help("Latest").with_focusable(false)]));
}
#[test]
fn range_and_toggle_interfaces_expose_read_only_and_mixed_states() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let mut progress = button("progress").with_focusable(false);
    progress.kind = Kind::Progress(0, 100, 37);
    let mut mixed = button("mixed");
    mixed.kind = Kind::Mixed;
    tree.data.lock().unwrap().publish(vec![progress, mixed]);
    let root: IRawElementProviderFragment = tree.root().into();
    unsafe {
        let first: IRawElementProviderSimple =
            root.Navigate(NavigateDirection_FirstChild)?.cast()?;
        let range: IRangeValueProvider =
            first.GetPatternProvider(UIA_RangeValuePatternId)?.cast()?;
        assert!(range.IsReadOnly()?.as_bool());
        assert_eq!(range.Value()?, 37.);
        assert_eq!(range.SetValue(20.).unwrap_err().code(), E_INVALIDARG);
        let last: IRawElementProviderSimple = root.Navigate(NavigateDirection_LastChild)?.cast()?;
        let toggle: IToggleProvider = last.GetPatternProvider(UIA_TogglePatternId)?.cast()?;
        assert_eq!(toggle.ToggleState()?, ToggleState_Indeterminate);
    }
    Ok(())
}

fn region(key: &str, role: Container) -> Node {
    Node::container(key.to_string(), key, role, D2D_RECT_F::default(), 0.)
}

fn row(key: &str, selected: bool, top: f32) -> Node {
    Node::new(
        key.into(),
        key,
        Kind::TreeItem(selected),
        D2D_RECT_F {
            left: 10.,
            right: 160.,
            top,
            bottom: top + 30.,
        },
        0.,
        false,
    )
}

#[test]
fn geometric_groups_are_not_input_or_focus_targets() {
    let mut s = Snapshot::default();
    s.publish(vec![
        row("parent", false, 10.).with_parent(2),
        row("nested", true, 46.).with_parent(0),
        region("tree", Container::Tree).with_parent(3),
        region("all", Container::Group),
    ]);
    let tree = &s.nodes[2];
    assert!(!tree.focusable && !tree.focus);
    assert!(!tree.accepts(&Request::Focus));
    assert!(!tree.accepts(&Request::Scroll));
    assert_eq!(tree.rect, s.nodes[3].rect);
    assert_eq!(tree.rect.bottom, 76.);
    assert_eq!(s.nodes[0].rect.bottom, 40.);
    assert_eq!(s.at_point(22., 65.), Some(s.nodes[1].id));
    assert_eq!(s.at_point(22., 43.), Some(tree.id));
    assert_eq!(s.at_point(1., 1.), None);
}

#[test]
fn requests_follow_instances_through_projection_changes() {
    let mut s = Snapshot::default();
    let a = || button("same").with_identity(17);
    let b = || button("same").with_identity(38);
    s.publish(vec![a().with_target(0), b().with_target(1)]);
    let id = s.nodes[0].id;
    s.pending.push_back((id, Request::Activate, None));
    s.publish(vec![
        region("items", Container::Group),
        b().with_target(0).with_parent(0),
        a().with_target(4).with_parent(0),
    ]);
    let action = s.take().unwrap();
    assert_eq!(action.identity, Some(17));
    assert_eq!(action.target, 4);
    assert_eq!(action.key, "same");
    assert_eq!(action.request, Request::Activate);
    s.pending.push_back((id, Request::Focus, None));
    s.publish(vec![button("same").with_identity(39).with_target(4)]);
    assert!(s.take().is_none());
    let replacement = s.nodes[0].id;
    assert_ne!(replacement, id);
    s.pending.push_back((replacement, Request::Activate, None));
    s.publish(vec![row("same", true, 0.).with_identity(39)]);
    assert!(s.take().is_none());
}

#[test]
fn queued_range_writes_use_current_bounds() {
    let mut s = Snapshot::default();
    let slider = |hi| {
        Node::new(
            "slider".into(),
            "Slider",
            Kind::Slider(0, hi, 4),
            D2D_RECT_F::default(),
            0.,
            false,
        )
    };
    s.publish(vec![slider(100)]);
    s.pending.push_back((s.nodes[0].id, Request::Set(99), None));
    s.publish(vec![slider(10)]);
    assert!(s.take().is_none());
}

#[test]
fn reparenting_without_reordering_is_a_structural_change() {
    let mut s = Snapshot::default();
    let frame = |i| {
        vec![
            region("one", Container::Group),
            region("two", Container::Group),
            button("move").with_parent(i),
        ]
    };
    assert!(s.publish(frame(0)));
    s.previous.take();
    assert!(s.publish(frame(1)));
    assert_eq!(s.hierarchy.parent(2), Some(1));
}

#[test]
fn com_fragments_navigate_groups_and_return_live_selection() -> Result<()> {
    use windows::Win32::System::{
        Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetUBound, SafeArrayGetVartype},
        Variant::VT_UNKNOWN,
    };
    use windows_core::IUnknown;
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let frame = |selected| {
        vec![
            row("parent", false, 0.).with_parent(3),
            row("nested", selected, 34.).with_parent(0),
            button("sibling"),
            region("tree", Container::Tree),
        ]
    };
    tree.data.lock().unwrap().publish(frame(true));
    let root: IRawElementProviderFragment = tree.root().into();
    unsafe {
        let parent = root.Navigate(NavigateDirection_FirstChild)?;
        let row = parent.Navigate(NavigateDirection_LastChild)?;
        let leaf = row.Navigate(NavigateDirection_FirstChild)?;
        let group = leaf
            .Navigate(NavigateDirection_Parent)?
            .Navigate(NavigateDirection_Parent)?;
        let sibling = group.Navigate(NavigateDirection_NextSibling)?;
        let endpoint: IRawElementProviderSimple = sibling.cast()?;
        endpoint.GetPatternProvider(UIA_InvokePatternId)?;
        let provider: IRawElementProviderSimple = leaf.cast()?;
        let item: ISelectionItemProvider = provider
            .GetPatternProvider(UIA_SelectionItemPatternId)?
            .cast()?;
        assert!(item.IsSelected()?.as_bool());
        let owner = item.SelectionContainer()?;
        let selection: ISelectionProvider =
            owner.GetPatternProvider(UIA_SelectionPatternId)?.cast()?;
        assert!(!selection.CanSelectMultiple()?.as_bool());
        let picked = selection.GetSelection()?;
        assert_eq!(SafeArrayGetVartype(picked)?, VT_UNKNOWN);
        assert_eq!(SafeArrayGetUBound(picked, 1)?, 0);
        let mut member: Option<IUnknown> = None;
        SafeArrayGetElement(picked, &0, std::ptr::from_mut(&mut member).cast())?;
        SafeArrayDestroy(picked)?;
        let live: IRawElementProviderSimple = member.unwrap().cast()?;
        let live: ISelectionItemProvider = live
            .GetPatternProvider(UIA_SelectionItemPatternId)?
            .cast()?;
        assert!(live.IsSelected()?.as_bool());
        tree.data.lock().unwrap().publish(frame(false));
        assert!(!live.IsSelected()?.as_bool());
        let empty = selection.GetSelection()?;
        assert_eq!(SafeArrayGetUBound(empty, 1)?, -1);
        SafeArrayDestroy(empty)?;
        tree.data.lock().unwrap().publish(vec![button("sibling")]);
        assert_eq!(
            live.IsSelected().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
        assert_eq!(
            selection.GetSelection().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn projected_tree_keeps_input_order_but_branches_have_their_own_children() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let mut input = crate::Input::<u8, u8>::default();
    let mut render = |open| {
        input.begin_pass(true);
        input.group("files", "Files", Container::Tree, |input| {
            let area = D2D_RECT_F {
                left: 0.,
                top: 0.,
                right: 32.,
                bottom: 32.,
            };
            input.register(area, 1, || ("Folder".into(), Kind::Expander(open)));
            input.register(area, 2, || ("Folder".into(), Kind::TreeItem(false)));
            input.set_semantic_parent(0, 1);
            if open {
                input.register(area, 3, || ("File".into(), Kind::TreeItem(true)));
                input.set_semantic_parent(2, 1);
            }
        });
        input.end_pass();
        input.clear_focus();
        for expected in if open {
            &[1, 2, 3, 1][..]
        } else {
            &[1, 2, 1][..]
        } {
            input.advance(1);
            assert_eq!(input.focus, Some(*expected));
        }
        let nodes = input.semantic_nodes(|id| id.to_string(), |_| false, |_| None);
        tree.data.lock().unwrap().publish(nodes);
    };
    render(true);
    let root: IRawElementProviderFragment = tree.root().into();
    let expand = |f: &IRawElementProviderFragment| -> Result<IExpandCollapseProvider> {
        let p: IRawElementProviderSimple = f.cast()?;
        unsafe { p.GetPatternProvider(UIA_ExpandCollapsePatternId)?.cast() }
    };
    unsafe {
        let folders = root.Navigate(NavigateDirection_FirstChild)?;
        let row = folders.Navigate(NavigateDirection_FirstChild)?;
        let arrow = expand(&row.Navigate(NavigateDirection_FirstChild)?)?;
        let leaf = expand(&row.Navigate(NavigateDirection_LastChild)?)?;
        let branch = expand(&row)?;
        assert_eq!(branch.ExpandCollapseState()?, ExpandCollapseState_Expanded);
        assert_eq!(arrow.ExpandCollapseState()?, ExpandCollapseState_Expanded);
        assert_eq!(leaf.ExpandCollapseState()?, ExpandCollapseState_LeafNode);
        assert_eq!(
            leaf.Expand().unwrap_err().code().0 as u32,
            UIA_E_INVALIDOPERATION
        );
        {
            let mut data = tree.data.lock().unwrap();
            let arrow_id = data.nodes[1].arrow.unwrap().0;
            data.pending
                .push_back((arrow_id, Request::Activate, Some(false)));
            let invocation = data.take().unwrap();
            assert_eq!(invocation.target, 0);
            assert_eq!(invocation.key, "1");
        }
        render(false);
        assert_eq!(branch.ExpandCollapseState()?, ExpandCollapseState_Collapsed);
        assert_eq!(arrow.ExpandCollapseState()?, ExpandCollapseState_Collapsed);
        assert_eq!(
            leaf.ExpandCollapseState().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn a_new_ambiguous_automation_key_cannot_inherit_a_queued_command() {
    let mut s = Snapshot::default();
    s.publish(vec![button("play")]);
    let id = s.nodes[0].id;
    s.pending.push_back((id, Request::Activate, None));
    s.publish(vec![button("play"), button("play")]);
    assert!(s.take().is_none());
    assert!(s.index(id).is_none());
}

#[test]
fn range_provider_reports_the_actual_page_up_step() -> Result<()> {
    use crate::{WindowRuntime, input::Navigation};
    for (lo, hi) in [(-256, 256), (0, 4), (0, 100)] {
        let mut w = WindowRuntime::<u8>::default();
        w.begin_pass(true);
        w.slider_base(D2D_RECT_F::default(), 0, "value", 0, (lo, hi));
        w.end_pass();
        w.advance(1);
        let Navigation::Set(0, step) = w.navigate(33, false) else {
            panic!("page up was not handled");
        };
        let tree = Tree {
            hwnd: 0,
            data: Arc::default(),
        };
        tree.data.lock().unwrap().publish(w.semantic_nodes(
            |_| "value".into(),
            |_| false,
            |_| None,
        ));
        let id = tree.data.lock().unwrap().nodes[0].id;
        let provider: IRawElementProviderSimple = tree.child(id).into();
        let range: IRangeValueProvider = unsafe {
            provider
                .GetPatternProvider(UIA_RangeValuePatternId)?
                .cast()?
        };
        assert_eq!(unsafe { range.LargeChange()? }, f64::from(step));
    }
    Ok(())
}

#[test]
fn event_batches_diff_only_live_changed_instances_and_coalesce_focus() {
    let mut s = Snapshot::default();
    let mut first = button("A");
    first.focus = true;
    s.publish(vec![first.clone(), button("B"), button("C")]);
    let initial = s.changes().unwrap();
    assert!(initial.structure);
    assert_eq!(initial.focus, Some(s.nodes[0].id));
    assert!(initial.properties.is_empty());
    first.focus = false;
    s.publish(vec![button("C"), first.clone(), button("D")]);
    let mut last = button("D");
    last.focus = true;
    s.publish(vec![button("C"), first, last]);
    let changes = s.changes().unwrap();
    assert!(changes.structure);
    assert_eq!(changes.focus, Some(s.nodes[2].id));
    assert_eq!(changes.properties.len(), 1);
    let (before, after) = &changes.properties[0];
    assert_eq!(before.name, "A");
    assert!(before.focus && !after.focus);
    assert!(s.changes().is_none());
}

#[test]
#[ignore = "measure UIA publication without a desktop, COM calls or tree construction"]
fn stable_snapshot_cost() {
    use std::{hint::black_box, time::Instant};
    for count in [128, 1024, 4096] {
        let template: Vec<_> = (0..count).map(|i| button(&format!("item{i}"))).collect();
        let mut s = Snapshot::default();
        let mut times = Vec::new();
        for i in 0..109 {
            let mut next = template.clone();
            next[i % count].focus = true;
            let start = Instant::now();
            black_box(s.publish(next));
            let ms = start.elapsed().as_secs_f64() * 1000.;
            s.previous.take();
            if i >= 8 {
                times.push(ms);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "UIA {count} nodes, median {:.4} ms, p95 {:.4} ms",
            times[50], times[95]
        );
    }
}

#[test]
fn stable_frames_refresh_selection_bounds_focus_and_commands() {
    let mut snapshot = Snapshot::default();
    for i in 0..6 {
        let selected = i % 2;
        let mut row = button("item").with_parent(1).with_target(i);
        row.kind = Kind::ListItem(selected == 0);
        row.focus = selected == 1;
        row.rect = D2D_RECT_F {
            left: 7.,
            top: 0.,
            right: 50. + i as f32,
            bottom: 8.,
        };
        let list = Node::container(
            "list".into(),
            "Files",
            Container::List,
            Default::default(),
            0.,
        );
        let id = snapshot.nodes.first().map(|node| node.id);
        assert!(snapshot.publish(vec![row, list]));
        snapshot.previous.take();
        assert_eq!(
            snapshot.hierarchy.selection(1).next(),
            (selected == 0).then_some(0)
        );
        assert_eq!(snapshot.nodes[1].rect.right, 50. + i as f32);
        assert_eq!(snapshot.nodes[0].focus, selected == 1);
        if let Some(id) = id {
            assert_eq!(id, snapshot.nodes[0].id);
            snapshot.pending.push_back((id, Request::Activate, None));
            assert_eq!(snapshot.take().unwrap().target, i);
        }
    }
    // A structural change still retires every stale provider.
    let id = snapshot.nodes[0].id;
    snapshot.publish(vec![button("item")]);
    assert!(snapshot.index(id).is_none());
}

#[test]
fn repeated_ambiguous_frames_cannot_reuse_provider_ids() {
    let mut snapshot = Snapshot::default();
    for _ in 0..5 {
        let previous: Vec<_> = snapshot.nodes.iter().map(|n| n.id).collect();
        snapshot.publish(vec![button("same"), button("same")]);
        assert!(previous.iter().all(|&id| snapshot.index(id).is_none()));
    }
}

#[test]
fn a_provider_tracks_button_enablement_and_progress_mode_without_changing_identity() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let root: IRawElementProviderFragment = tree.root().into();
    let publish = |enabled| {
        let mut action = button("start").with_focusable(enabled);
        action.focus = enabled;
        let mut status = button("status").with_focusable(false);
        status.kind = if enabled {
            Kind::Progress(0, 100, 100)
        } else {
            action.kind = Kind::DisabledButton;
            Kind::Indeterminate
        };
        tree.data.lock().unwrap().publish(vec![action, status]);
    };
    publish(true);
    unsafe {
        let action: IRawElementProviderSimple =
            root.Navigate(NavigateDirection_FirstChild)?.cast()?;
        let status: IRawElementProviderSimple =
            root.Navigate(NavigateDirection_LastChild)?.cast()?;
        for enabled in [true, false, true] {
            publish(enabled);
            assert_eq!(
                i32::try_from(&action.GetPropertyValue(UIA_ControlTypePropertyId)?)?,
                UIA_ButtonControlTypeId.0
            );
            assert_eq!(
                i32::try_from(&status.GetPropertyValue(UIA_ControlTypePropertyId)?)?,
                UIA_ProgressBarControlTypeId.0
            );
            for flag in [
                UIA_IsKeyboardFocusablePropertyId,
                UIA_HasKeyboardFocusPropertyId,
            ] {
                assert_eq!(bool::try_from(&action.GetPropertyValue(flag)?)?, enabled);
                assert!(!bool::try_from(&status.GetPropertyValue(flag)?)?);
            }
            assert_eq!(
                action.GetPatternProvider(UIA_InvokePatternId).is_ok(),
                enabled
            );
            assert_eq!(
                status.GetPatternProvider(UIA_RangeValuePatternId).is_ok(),
                enabled
            );
        }
    }
    Ok(())
}

#[test]
fn queued_expand_and_collapse_do_not_toggle_an_already_satisfied_state() {
    for control in [Kind::Combo, Kind::Expander] {
        let mut snapshot = Snapshot::default();
        let frame = |open| {
            let mut node = button("disclosure");
            node.kind = control(open);
            vec![node]
        };
        snapshot.publish(frame(false));
        let id = snapshot.nodes[0].id;
        for desired in [true, false] {
            for _ in 0..2 {
                snapshot
                    .pending
                    .push_back((id, Request::Activate, Some(desired)));
            }
            assert_eq!(snapshot.take().unwrap().request, Request::Activate);
            snapshot.publish(frame(desired));
            assert!(snapshot.take().is_none());
            assert!(snapshot.pending.is_empty());
        }
    }
}

#[test]
fn edit_providers_reject_invalid_values_and_follow_the_live_snapshot() -> Result<()> {
    use windows_core::{HSTRING, PCWSTR, w};
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let frame = |query: &str| {
        let mut edit = button("offset");
        edit.kind = Kind::Edit(-9999, 9999, "-3".into());
        let mut search = button("search");
        search.kind = Kind::Search(query.into());
        vec![edit, search]
    };
    tree.data.lock().unwrap().publish(frame("中文😀"));
    let root: IRawElementProviderFragment = tree.root().into();
    unsafe {
        let edit: IRawElementProviderSimple =
            root.Navigate(NavigateDirection_FirstChild)?.cast()?;
        assert!(edit.GetPatternProvider(UIA_RangeValuePatternId).is_err());
        let offset: IValueProvider = edit.GetPatternProvider(UIA_ValuePatternId)?.cast()?;
        let field: IRawElementProviderSimple =
            root.Navigate(NavigateDirection_LastChild)?.cast()?;
        let search: IValueProvider = field.GetPatternProvider(UIA_ValuePatternId)?.cast()?;
        assert_eq!(String::from_utf16(&offset.Value()?).unwrap(), "-3");
        assert_eq!(String::from_utf16(&search.Value()?).unwrap(), "中文😀");
        assert!(!search.IsReadOnly()?.as_bool());
        for bad in [
            w!("-10000"),
            w!("10000"),
            w!("3.5"),
            w!("2147483648"),
            w!(" "),
        ] {
            assert_eq!(offset.SetValue(bad).unwrap_err().code(), E_INVALIDARG);
        }
        let invalid_utf16 = [0xd800u16, 0];
        let long = HSTRING::from("😀".repeat(crate::primitives::search::LIMIT + 1));
        for bad in [
            PCWSTR::null(),
            PCWSTR(invalid_utf16.as_ptr()),
            w!("a\nb"),
            PCWSTR(long.as_ptr()),
        ] {
            assert_eq!(search.SetValue(bad).unwrap_err().code(), E_INVALIDARG);
        }
        assert!(tree.data.lock().unwrap().pending.is_empty());
        tree.data.lock().unwrap().publish(frame("new"));
        assert_eq!(String::from_utf16(&search.Value()?).unwrap(), "new");
        tree.data.lock().unwrap().publish(vec![]);
        assert_eq!(
            search.IsReadOnly().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn tabs_keep_a_single_required_selection_and_detach_removed_items() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let frame = |first_selected| {
        let mut a = button("a").with_parent(0);
        a.kind = Kind::TabItem(first_selected);
        let mut b = button("b").with_parent(0);
        b.kind = Kind::TabItem(!first_selected);
        vec![region("tabs", Container::Tab), a, b]
    };
    tree.data.lock().unwrap().publish(frame(true));
    let root: IRawElementProviderFragment = tree.root().into();
    unsafe {
        let tabs = root.Navigate(NavigateDirection_FirstChild)?;
        let group: IRawElementProviderSimple = tabs.cast()?;
        let selection: ISelectionProvider =
            group.GetPatternProvider(UIA_SelectionPatternId)?.cast()?;
        assert!(!selection.CanSelectMultiple()?.as_bool());
        assert!(selection.IsSelectionRequired()?.as_bool());
        let a: IRawElementProviderSimple = tabs.Navigate(NavigateDirection_FirstChild)?.cast()?;
        let item: ISelectionItemProvider =
            a.GetPatternProvider(UIA_SelectionItemPatternId)?.cast()?;
        item.AddToSelection()?;
        assert_eq!(
            item.RemoveFromSelection().unwrap_err().code().0 as u32,
            UIA_E_INVALIDOPERATION
        );
        tree.data.lock().unwrap().publish(frame(false));
        assert!(!item.IsSelected()?.as_bool());
        assert_eq!(
            item.AddToSelection().unwrap_err().code().0 as u32,
            UIA_E_INVALIDOPERATION
        );
        assert!(tree.data.lock().unwrap().pending.is_empty());
        tree.data.lock().unwrap().publish(vec![]);
        assert_eq!(
            item.RemoveFromSelection().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn focus_and_runtime_ids_follow_the_instance_across_reordering() -> Result<()> {
    use windows::Win32::System::{
        Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetUBound, SafeArrayGetVartype},
        Variant::VT_I4,
    };
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let root: IRawElementProviderFragmentRoot = tree.root().into();
    let focused_id = || -> Result<[i32; 2]> {
        unsafe {
            let id = root.GetFocus()?.GetRuntimeId()?;
            let mut parts = [0i32; 2];
            assert_eq!(SafeArrayGetVartype(id)?, VT_I4);
            assert_eq!(SafeArrayGetUBound(id, 1)?, 1);
            for (index, part) in parts.iter_mut().enumerate() {
                SafeArrayGetElement(id, &(index as i32), std::ptr::from_mut(part).cast())?;
            }
            SafeArrayDestroy(id)?;
            Ok(parts)
        }
    };
    let mut a = button("a");
    let mut b = button("b");
    assert!(focused_id().is_err());
    a.focus = true;
    tree.data
        .lock()
        .unwrap()
        .publish(vec![a.clone(), b.clone()]);
    let first = focused_id()?;
    assert_eq!(first[0], UiaAppendRuntimeId as i32);
    tree.data
        .lock()
        .unwrap()
        .publish(vec![b.clone(), a.clone()]);
    assert_eq!(focused_id()?, first);
    b.focus = true;
    a.focus = false;
    tree.data.lock().unwrap().publish(vec![b, a]);
    assert_ne!(focused_id()?, first);
    tree.data.lock().unwrap().dead = true;
    assert_eq!(
        focused_id().unwrap_err().code().0 as u32,
        UIA_E_ELEMENTNOTAVAILABLE
    );
    Ok(())
}
