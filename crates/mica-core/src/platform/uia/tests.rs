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
    use crate::{WindowRuntime, draw::rect_f, platform::tests::Window};
    use windows::Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::WindowsAndMessaging::{WM_GETOBJECT, WM_NCDESTROY},
    };
    let window = Window::new(-31000)?;
    let h = window.0;
    super::message(h, WM_GETOBJECT, WPARAM(0), LPARAM(UiaRootObjectId as isize));
    let root: IRawElementProviderFragmentRoot = super::lookup(h).unwrap().root().into();
    let mut input = WindowRuntime::<u8>::default();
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

fn editor(text: &str, limit: usize, multiline: bool, read_only: bool) -> Node {
    let mut n = button("text");
    n.kind = Kind::Text(text.into());
    n.editor = Some(Arc::new(crate::text::Editor {
        policy: crate::text::edit::Policy {
            limit,
            multiline,
            read_only,
        },
        selection: 0..0,
        caret: 0,
        geometry: Default::default(),
    }));
    n
}

#[test]
fn value_validation_follows_the_editor_at_enqueue_and_delivery() {
    let mut s = Snapshot::default();
    let line = "中".repeat(129);
    let mut search = button("search");
    search.kind = Kind::Search("".into());
    assert!(!search.accepts(&Request::Text(line.clone())));
    s.publish(vec![editor("", 4096, false, false)]);
    let id = s.nodes[0].id;
    assert!(s.nodes[0].accepts(&Request::Text(line.clone())));
    s.pending.push_back((id, Request::Text(line.clone()), None));
    assert_eq!(s.take().unwrap().request, Request::Text(line.clone()));
    s.pending.push_back((id, Request::Text(line), None));
    s.publish(vec![editor("", 8, false, false)]);
    assert!(s.take().is_none());
    assert!(!s.nodes[0].accepts(&Request::Text("a\nb".into())));
    s.publish(vec![editor("", 8, true, false)]);
    assert!(s.nodes[0].accepts(&Request::Text("a\nb".into())));
    s.pending.push_back((id, Request::Text("x".into()), None));
    s.publish(vec![editor("", 8, true, true)]);
    assert!(s.take().is_none());
    s.pending
        .push_back((id, Request::TextSelection(0..0, "".into()), None));
    s.publish(vec![editor("replacement", 4096, true, true)]);
    assert!(s.take().is_none());
}

#[test]
fn geometry_changes_coalesce_and_offscreen_does_not_repeat() {
    let mut s = Snapshot::default();
    s.frame.client = [10., 5., 240., 100.];
    let item = |top| vec![row("item", false, top)];
    assert!(s.publish(item(0.)));
    s.changes();
    assert!(s.publish(item(10.)));
    assert!(!s.publish(item(100.)));
    let changes = s.changes().unwrap();
    assert!(!changes.structure);
    assert_eq!(changes.properties.len(), 1);
    let (a, b) = &changes.properties[0];
    assert_eq!(a.screen, [20., 5., 150., 30.]);
    assert_eq!(b.screen, [0.; 4]);
    assert!(!s.publish(item(120.)));
    assert!(s.publish(item(0.)));
    s.changes();
    s.frame.client[0] = 42.;
    assert!(s.publish(item(0.)));
    assert_eq!(s.changes().unwrap().properties[0].1.screen[0], 52.);
}

#[test]
fn partial_snapshot_keeps_unchanged_nodes_and_merges_pending_full_refresh() {
    let mut s = Snapshot::default();
    let view = || (0..1000).map(|i| button(&i.to_string())).collect();
    s.publish(view());
    s.changes();
    s.publish(view());
    let unchanged = s.nodes[21].name.as_ptr();
    assert_eq!(
        s.patch(s.frame, 1000, vec![(941, button("941").with_help("A"))]),
        Some(true)
    );
    assert_eq!(s.nodes[21].name.as_ptr(), unchanged);
    assert_eq!(s.patches.len(), 1);
    assert_eq!(
        s.patch(s.frame, 1000, vec![(941, button("941").with_help("B"))]),
        Some(false)
    );
    let delta = s.changes().unwrap();
    assert_eq!(delta.properties.len(), 1);
    assert_eq!(delta.properties[0].0.help, "");
    assert_eq!(delta.properties[0].1.help, "B");
    assert_eq!(
        s.patch(s.frame, 1000, vec![(941, button("941"))]),
        Some(true)
    );
    assert_eq!(s.patch(s.frame, 1000, vec![(941, button("other"))]), None);
    assert!(!s.publish(view()));
    assert_eq!(s.changes().unwrap().properties[0].0.help, "B");
}

#[test]
fn caret_pattern_preserves_selection_direction_and_isolated_tree_identity() -> Result<()> {
    use windows_core::{BOOL, BSTR};
    let text = "a👩🏽‍🔧b";
    let selection = 1..text.len() - 1;
    let project = |backward| {
        let mut node = editor(text, 50, false, false).with_identity(77);
        node.focus = true;
        let editor = Arc::get_mut(node.editor.as_mut().unwrap()).unwrap();
        editor.selection = selection.clone();
        editor.caret = if backward {
            selection.start
        } else {
            selection.end
        };
        node
    };
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let other = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let id = {
        let mut data = tree.data.lock().unwrap();
        data.publish(vec![project(false)]);
        data.changes();
        data.nodes[0].id
    };
    other.data.lock().unwrap().publish(vec![project(false)]);
    unsafe {
        let provider: IRawElementProviderSimple = tree.child(id).into();
        let text2: ITextProvider2 = provider.GetPatternProvider(UIA_TextPattern2Id)?.cast()?;
        let mut active = BOOL::default();
        let forward = text2.GetCaretRange(&mut active)?;
        assert!(active.as_bool());
        assert_eq!(forward.GetText(-1)?, BSTR::from(""));
        forward.ExpandToEnclosingUnit(TextUnit_Character)?;
        assert_eq!(forward.GetText(-1)?, BSTR::from("b"));
        {
            let mut data = tree.data.lock().unwrap();
            let frame = data.frame;
            assert!(data.patch(frame, 1, vec![(0, project(true))]).is_some());
            let changes = data.changes().unwrap();
            assert!(!changes.structure);
            assert_eq!(changes.properties.len(), 1);
        }
        let backward = text2.GetCaretRange(&mut active)?;
        backward.ExpandToEnclosingUnit(TextUnit_Character)?;
        assert_eq!(backward.GetText(-1)?, BSTR::from("👩🏽‍🔧"));
        let peer: IRawElementProviderSimple = other.child(id).into();
        let other_text: ITextProvider = peer.GetPatternProvider(UIA_TextPatternId)?.cast()?;
        assert_eq!(
            backward
                .Compare(&other_text.DocumentRange()?)
                .unwrap_err()
                .code(),
            E_INVALIDARG
        );
        let mut inactive = project(true);
        inactive.focus = false;
        tree.data.lock().unwrap().publish(vec![inactive]);
        text2.GetCaretRange(&mut active)?;
        assert!(!active.as_bool());
        tree.data.lock().unwrap().publish(vec![]);
        assert_eq!(
            text2.GetCaretRange(&mut active).unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn document_range_moves_by_grapheme_and_rejects_a_replaced_editor() -> Result<()> {
    use windows_core::BSTR;
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let text = "A👩🏽‍🔧B\n中文";
    let id = {
        let mut s = tree.data.lock().unwrap();
        s.publish(vec![editor(text, 4096, true, false)]);
        s.nodes[0].id
    };
    unsafe {
        let p: IRawElementProviderSimple = tree.child(id).into();
        let text_pattern: ITextProvider = p.GetPatternProvider(UIA_TextPatternId)?.cast()?;
        let doc = text_pattern.DocumentRange()?;
        assert_eq!(doc.GetText(-1)?, BSTR::from(text));
        assert_eq!(doc.GetText(2)?, BSTR::from("A"));
        let unit = doc.Clone()?;
        assert!(unit.Compare(&doc)?.as_bool());
        unit.ExpandToEnclosingUnit(TextUnit_Character)?;
        assert_eq!(unit.GetText(-1)?, BSTR::from("A"));
        assert_eq!(unit.Move(TextUnit_Character, 1)?, 1);
        assert_eq!(unit.GetText(-1)?, BSTR::from("👩🏽‍🔧"));
        assert_eq!(
            unit.MoveEndpointByUnit(TextPatternRangeEndpoint_End, TextUnit_Character, 1)?,
            1
        );
        assert_eq!(unit.GetText(-1)?, BSTR::from("👩🏽‍🔧B"));
        let result = doc.FindText(&"中文".into(), false, false)?;
        assert_eq!(result.GetText(-1)?, BSTR::from("中文"));
        let emoji = doc.FindText(&"👩".into(), false, false)?;
        assert_eq!(emoji.GetText(-1)?, BSTR::from("👩🏽‍🔧"));
        unit.MoveEndpointByRange(
            TextPatternRangeEndpoint_Start,
            &result,
            TextPatternRangeEndpoint_Start,
        )?;
        assert_eq!(unit.GetText(-1)?, BSTR::from(""));
        tree.data.lock().unwrap().publish(vec![]);
        assert_eq!(
            doc.GetText(-1).unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn text_pattern_reads_directwrite_lines_and_the_committed_selection() -> Result<()> {
    use crate::{
        Element,
        draw::multiline_layout,
        testing::TestApp,
        text::TextEdit,
        text::{Editor, Geometry},
    };
    use windows::Win32::System::Ole::{SafeArrayDestroy, SafeArrayGetElement, SafeArrayGetUBound};
    use windows_core::{BSTR, IUnknown};

    // A real DirectWrite layout, including a supplementary character before
    // the selection, exercises UTF-16 / UTF-8 conversion across lines.
    let text = "Alpha beta\n中😀文\nALPHA end";
    let mut edit = TextEdit::multiline(text);
    let start = text.find("😀").unwrap();
    let end = text.find(" end").unwrap();
    edit.set_selection(start..end);
    edit.set_read_only(true);
    let mut app = TestApp::with_model(
        300.,
        120.,
        edit,
        |edit, _| {
            Element::<u8>::control(
                (),
                |_, _| Default::default(),
                move |(), ui, area| {
                    ui.input
                        .register(area, 1, || ("Notes".into(), Kind::Text(edit.text().into())));
                    ui.input.attach_editor(|| Editor {
                        policy: edit.policy,
                        selection: edit.selection(),
                        caret: edit.caret(),
                        geometry: Geometry {
                            line: Some(
                                multiline_layout(ui.dw, edit.text(), area.right - area.left)
                                    .expect("DirectWrite multiline layout"),
                            ),
                            origin: Default::default(),
                            clip: area,
                            multiline: true,
                        },
                    });
                },
            )
        },
        |_, _| false,
    );
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let id = {
        let mut s = tree.data.lock().unwrap();
        s.publish(app.semantics(|_| "notes".into()));
        s.nodes[0].id
    };
    unsafe {
        let provider: IRawElementProviderSimple = tree.child(id).into();
        let pattern: ITextProvider = provider.GetPatternProvider(UIA_TextPatternId)?.cast()?;
        assert_eq!(
            pattern.SupportedTextSelection()?,
            SupportedTextSelection_Single
        );
        let selection = pattern.GetSelection()?;
        assert_eq!(SafeArrayGetUBound(selection, 1)?, 0);
        let mut raw: Option<IUnknown> = None;
        SafeArrayGetElement(selection, &0, std::ptr::from_mut(&mut raw).cast())?;
        SafeArrayDestroy(selection)?;
        let selected: ITextRangeProvider = raw.unwrap().cast()?;
        assert_eq!(selected.GetText(-1)?, BSTR::from("😀文\nALPHA"));
        assert_eq!(
            selected.AddToSelection().unwrap_err().code().0 as u32,
            UIA_E_INVALIDOPERATION
        );
        assert_eq!(
            selected.RemoveFromSelection().unwrap_err().code().0 as u32,
            UIA_E_INVALIDOPERATION
        );
        let element = selected.GetEnclosingElement()?;
        let value: IValueProvider = element.GetPatternProvider(UIA_ValuePatternId)?.cast()?;
        assert!(value.IsReadOnly()?.as_bool());
        let readonly = selected.FindAttribute(UIA_IsReadOnlyAttributeId, &true.into(), false)?;
        assert!(readonly.Compare(&selected)?.as_bool());
        app.model.set_read_only(false);
        app.redraw();
        tree.data
            .lock()
            .unwrap()
            .publish(app.semantics(|_| "notes".into()));
        assert!(!bool::try_from(
            &selected.GetAttributeValue(UIA_IsReadOnlyAttributeId)?
        )?);

        selected.ExpandToEnclosingUnit(TextUnit_Line)?;
        assert_eq!(selected.GetText(-1)?, BSTR::from("中😀文\n"));
        assert_eq!(selected.Move(TextUnit_Line, -50)?, -1);
        assert_eq!(selected.GetText(-1)?, BSTR::from("Alpha beta\n"));
        assert_eq!(selected.Move(TextUnit_Line, 50)?, 2);
        assert_eq!(selected.GetText(-1)?, BSTR::from("ALPHA end"));
    }
    Ok(())
}

#[test]
fn searching_a_subrange_respects_direction_case_words_and_paragraph_boundaries() -> Result<()> {
    use windows_core::BSTR;
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let text = "Alpha beta\n中😀文\nALPHA end";
    let id = {
        let mut s = tree.data.lock().unwrap();
        s.publish(vec![editor(text, 4096, true, false)]);
        s.nodes[0].id
    };
    unsafe {
        let p: IRawElementProviderSimple = tree.child(id).into();
        let pattern: ITextProvider = p.GetPatternProvider(UIA_TextPatternId)?.cast()?;
        let doc = pattern.DocumentRange()?;
        let needle = BSTR::from("alpha");
        let first = doc.FindText(&needle, false, true)?;
        let last = doc.FindText(&needle, true, true)?;
        assert_eq!(first.GetText(-1)?, BSTR::from("Alpha"));
        assert_eq!(last.GetText(-1)?, BSTR::from("ALPHA"));
        assert!(doc.FindText(&needle, false, false).is_err());
        assert_eq!(
            doc.FindText(&BSTR::new(), false, true).unwrap_err().code(),
            E_INVALIDARG
        );
        assert!(
            first.CompareEndpoints(
                TextPatternRangeEndpoint_End,
                &last,
                TextPatternRangeEndpoint_Start
            )? < 0
        );
        last.ExpandToEnclosingUnit(TextUnit_Paragraph)?;
        assert_eq!(last.GetText(-1)?, BSTR::from("ALPHA end"));
        assert!(last.FindText(&"beta".into(), true, true).is_err());
        assert_eq!(last.Move(TextUnit_Paragraph, -1)?, -1);
        assert_eq!(last.GetText(-1)?, BSTR::from("中😀文\n"));
        assert_eq!(last.Move(TextUnit_Paragraph, 0)?, 0);
        assert_eq!(
            last.MoveEndpointByUnit(TextPatternRangeEndpoint_Start, TextUnit_Word, -1)?,
            -1
        );
        assert_eq!(last.GetText(-1)?, BSTR::from("beta\n中😀文\n"));
        first.ExpandToEnclosingUnit(TextUnit_Word)?;
        assert_eq!(first.GetText(-1)?, BSTR::from("Alpha "));
        assert_eq!(first.Move(TextUnit_Word, 1)?, 1);
        assert_eq!(first.GetText(-1)?, BSTR::from("beta\n"));
        first.ExpandToEnclosingUnit(TextUnit_Document)?;
        assert!(first.Compare(&doc)?.as_bool());
        assert_eq!(first.GetText(-2).unwrap_err().code(), E_INVALIDARG);
    }
    Ok(())
}

#[test]
fn virtual_item_binds_only_to_the_requested_row_and_collection_revision() -> Result<()> {
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let container = |revision| {
        let mut n = region("list", Container::List).with_identity(42);
        n.collection = Some((1_000_000, revision));
        n
    };
    let id = {
        let mut s = tree.data.lock().unwrap();
        s.publish(vec![container(2)]);
        s.nodes[0].id
    };
    unsafe {
        let group: IRawElementProviderSimple = tree.child(id).into();
        let list: IItemContainerProvider = group
            .GetPatternProvider(UIA_ItemContainerPatternId)?
            .cast()?;
        let p = list.FindItemByProperty(None, UIA_AutomationIdPropertyId, &"item/999999".into())?;
        let check_position = || -> Result<()> {
            assert_eq!(
                i32::try_from(&p.GetPropertyValue(UIA_PositionInSetPropertyId)?)?,
                1_000_000
            );
            assert_eq!(
                i32::try_from(&p.GetPropertyValue(UIA_SizeOfSetPropertyId)?)?,
                1_000_000
            );
            Ok(())
        };
        check_position()?;
        let fragment: IRawElementProviderFragment = p.cast()?;
        assert!(fragment.Navigate(NavigateDirection_Parent).is_ok());
        assert!(fragment.GetRuntimeId().is_err());
        let item: IVirtualizedItemProvider =
            p.GetPatternProvider(UIA_VirtualizedItemPatternId)?.cast()?;
        assert!(bool::try_from(
            &p.GetPropertyValue(UIA_IsOffscreenPropertyId)?
        )?);
        assert_eq!(tree.data.lock().unwrap().nodes.len(), 1);
        let mut last = button("last").with_parent(0);
        last.item = Some(999999);
        tree.data.lock().unwrap().publish(vec![container(2), last]);
        item.Realize()?;
        check_position()?;
        let runtime_id = fragment.GetRuntimeId()?;
        windows::Win32::System::Ole::SafeArrayDestroy(runtime_id)?;
        assert!(p.GetPatternProvider(UIA_InvokePatternId).is_ok());
        tree.data.lock().unwrap().publish(vec![container(3)]);
        assert!(fragment.Navigate(NavigateDirection_Parent).is_err());
        assert_eq!(
            item.Realize().unwrap_err().code().0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
}

#[test]
fn virtual_enumeration_skips_past_live_and_unrealized_rows_and_rejects_deleted_owners() -> Result<()>
{
    use windows::Win32::System::Variant::{VARIANT, VT_BSTR};
    let tree = Tree {
        hwnd: 0,
        data: Arc::default(),
    };
    let frame = |revision| {
        let mut list = region("list", Container::List).with_identity(42);
        list.collection = Some((3, revision));
        let mut second = button("second").with_parent(0);
        second.item = Some(1);
        vec![list, second]
    };
    let id = {
        let mut s = tree.data.lock().unwrap();
        s.publish(frame(1));
        s.changes();
        s.nodes[0].id
    };
    unsafe {
        let p: IRawElementProviderSimple = tree.child(id).into();
        let list: IItemContainerProvider =
            p.GetPatternProvider(UIA_ItemContainerPatternId)?.cast()?;
        let any = UIA_PROPERTY_ID(0);
        let blank = VARIANT::default();
        let string = |v: VARIANT| {
            assert_eq!(v.vt(), VT_BSTR);
            String::from_utf16(&v.Anonymous.Anonymous.Anonymous.bstrVal).unwrap()
        };
        let first = list.FindItemByProperty(None, any, &blank)?;
        assert_eq!(
            string(first.GetPropertyValue(UIA_AutomationIdPropertyId)?),
            "item/0"
        );
        let second = list.FindItemByProperty(&first, any, &blank)?;
        assert!(second.GetPatternProvider(UIA_InvokePatternId).is_ok());
        assert_eq!(
            string(second.GetPropertyValue(UIA_NamePropertyId)?),
            "second"
        );
        let third = list.FindItemByProperty(&second, any, &blank)?;
        assert_eq!(
            string(third.GetPropertyValue(UIA_AutomationIdPropertyId)?),
            "item/2"
        );
        assert!(list.FindItemByProperty(&third, any, &blank).is_err());
        assert!(
            list.FindItemByProperty(&second, UIA_AutomationIdPropertyId, &"item/0".into())
                .is_err()
        );
        assert_eq!(
            list.FindItemByProperty(&p, any, &blank).unwrap_err().code(),
            E_INVALIDARG
        );
        assert_eq!(
            list.FindItemByProperty(None, UIA_AutomationIdPropertyId, &1i32.into())
                .unwrap_err()
                .code(),
            E_INVALIDARG
        );
        {
            let mut s = tree.data.lock().unwrap();
            assert!(s.publish(frame(2)));
            assert!(s.changes().unwrap().structure);
        }
        assert_eq!(
            list.FindItemByProperty(&first, any, &blank)
                .unwrap_err()
                .code()
                .0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
        let current = list.FindItemByProperty(None, any, &blank)?;
        tree.data.lock().unwrap().publish(vec![]);
        tree.data.lock().unwrap().publish(frame(2));
        assert_eq!(
            current
                .GetPropertyValue(UIA_AutomationIdPropertyId)
                .err()
                .unwrap()
                .code()
                .0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
        assert_eq!(
            list.FindItemByProperty(None, any, &blank)
                .unwrap_err()
                .code()
                .0 as u32,
            UIA_E_ELEMENTNOTAVAILABLE
        );
    }
    Ok(())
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
        let detailed: ISelectionProvider2 =
            owner.GetPatternProvider(UIA_SelectionPattern2Id)?.cast()?;
        assert_eq!(detailed.ItemCount()?, 1);
        for member in [
            detailed.FirstSelectedItem()?,
            detailed.CurrentSelectedItem()?,
            detailed.LastSelectedItem()?,
        ] {
            assert!(bool::try_from(
                &member.GetPropertyValue(UIA_SelectionItemIsSelectedPropertyId)?
            )?);
        }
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
        assert_eq!(detailed.ItemCount()?, 0);
        assert!(detailed.CurrentSelectedItem().is_err());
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
    let mut input = crate::WindowRuntime::<u8, u8>::default();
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
        w.slider_base(
            D2D_RECT_F::default(),
            0,
            "value",
            0,
            (lo, hi),
            Default::default(),
        );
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
        let long = HSTRING::from("😀".repeat(crate::text::search::LIMIT + 1));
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
