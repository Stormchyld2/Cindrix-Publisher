//! The Standard Mode Layers panel: `craft-layers` over DesignCraft's own layers and page objects.
//!
//! `DocTree` is a read-only snapshot of the active document (its layers, and under each layer the objects of the
//! current spread, groups open to their members) in the shape `craft_layers::ui::tree::LayerTree` asks for. The panel
//! reports what the user did as events; `commands` turns each event into the registered commands the Expert Mode
//! panel and the CLI already run (`layer.set`, `object.setFlags`, `object.reorder`, `object.opacity`, `selection.set`…),
//! so every change takes the existing command, undo and save path. Nothing here edits the document directly and no
//! second layer model is kept: the tree is rebuilt from the document each pass.

use craft_behavior::{EditEvent, SelectionChange};
use craft_layers::ui::panel::{LayerColumn, LayerDrop, LayerPosition, LayersEvent, LayersFooterAction, LayersPanel};
use craft_layers::ui::tree::{
    LayerInfo, LayerKind, LayerLocks, LayerPart, LayerProperties, LayerRowKey, LayerSelection, LayerTree, LayersFooterState, LockKind,
    MaskInfo, SubRowGroup, SubRows,
};
use craft_ui::contract::{Entry, PlainData, Tracked};
use designcraft_color::BlendMode;
use designcraft_doc::{Content, Document, Item, ItemId, SpreadRef};
use serde_json::{Value, json};

use crate::DesignApp;

type Command = (&'static str, Value);

/// A row of the tree: a layer, or an object on a spread (a group's members sit under the group).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PlainData)]
pub(crate) enum Key {
    Layer(u64),
    Object(u64),
}

#[derive(Clone, Debug, PlainData)]
struct Node {
    key: Key,
    parent: Option<Key>,
    info: LayerInfo,
    open: bool,
}

/// The active object's blend, opacity and lock rows, as plain values.
#[derive(Clone, Debug, PlainData)]
struct Props {
    blend: String,
    group: bool,
    opacity: f64,
    locked: bool,
}

/// The snapshot the panel reads.
#[derive(Clone, Debug, Default, PlainData)]
pub(crate) struct DocTree {
    nodes: Vec<Node>,
    selection: LayerSelection<Key>,
    props: Option<Props>,
    delete_label: String,
}

/// The nesting limit for listing group members, as the Expert Mode panel keeps.
const MAX_DEPTH: usize = 32;

fn locked(all: bool) -> LayerLocks {
    let mut locks = LayerLocks::default();
    locks.all = all;
    locks
}

fn blend_key(b: BlendMode) -> String {
    format!("{b:?}")
}

fn blend_of(key: &str) -> Option<BlendMode> {
    BlendMode::ALL.into_iter().find(|b| blend_key(*b) == key)
}

fn kind_of(it: &Item) -> LayerKind {
    match &it.content {
        Content::Text(_) => LayerKind::Text,
        Content::Graphic(_) => LayerKind::Image,
        Content::Group { .. } => LayerKind::Group,
        Content::Unassigned => LayerKind::Shape,
    }
}

fn object_info(doc: &Document, it: &Item, layer_visible: bool) -> LayerInfo {
    let mut info = LayerInfo::new(crate::panels::layers::item_label(doc, it), kind_of(it));
    info.visible = !it.hidden;
    info.dimmed = it.hidden || !layer_visible;
    info.locks = locked(it.locked);
    info.blend_key = blend_key(it.blend);
    info.blend_label = (it.blend != BlendMode::Normal).then(|| it.blend.label().to_owned());
    info.renamable = true;
    // A clipping path is a vector mask the author can see on the row; the original graphic is untouched.
    if let Content::Graphic(g) = &it.content
        && g.clip.is_some()
    {
        info.masks.push(MaskInfo::new(LayerPart::VectorMask, true, true));
    }
    mark_effects_and_fades(it, &mut info);
    if let Content::Graphic(g) = &it.content
        && let Some(adjust) = &g.adjust
    {
        info.description = Some(if adjust.enabled { "Image adjustments applied; the original image is unchanged." } else { "Image adjustments are switched off." }.to_owned());
        info.has_effects |= adjust.is_active();
    }
    info
}

/// The effects that are on, and the fades that mask the object, as the row's indicators: both are settings on the object
/// (`object.effects`, `object.gradientFeather`…) and nothing is kept here.
fn mark_effects_and_fades(it: &Item, info: &mut LayerInfo) {
    use craft_layers::ui::filter::EffectKind;
    let fx = &it.effects;
    let kinds = [
        (fx.drop_shadow.on, EffectKind::DropShadow),
        (fx.inner_shadow.on, EffectKind::InnerShadow),
        (fx.outer_glow.on, EffectKind::OuterGlow),
        (fx.inner_glow.on, EffectKind::InnerGlow),
        (fx.bevel.on, EffectKind::BevelEmboss),
        (fx.satin.on, EffectKind::Satin),
    ];
    info.effect_kinds = kinds.iter().filter(|(on, _)| *on).map(|(_, k)| *k).collect();
    info.has_effects = !info.effect_kinds.is_empty();
    // A gradient, directional or basic feather fades the object out: a mask on its row.
    if fx.gradient_feather.on || fx.directional_feather.on || fx.feather > 0.0 {
        info.masks.push(MaskInfo::new(LayerPart::LayerMask, true, true));
    }
}

impl DocTree {
    /// The tree of the active document's current spread. `open` holds the rows the user opened or closed.
    pub(crate) fn of(app: &DesignApp, open: &std::collections::HashMap<Key, bool>) -> Option<DocTree> {
        let st = app.session.active()?;
        let doc = st.doc.clone();
        let fallback = if st.editing_parents { SpreadRef::Parent(0) } else { SpreadRef::Doc(0) };
        let (spread_ref, _) = crate::canvas::current_spread_page(app).unwrap_or((fallback, 0));
        let items = doc.spread(spread_ref).map(|sp| sp.items.clone()).unwrap_or_default();
        let active = st.active_layer;
        let mut nodes = Vec::new();
        for l in &doc.layers {
            let key = Key::Layer(l.id.0);
            let is_open = open.get(&key).copied().unwrap_or(l.id == active);
            let mut info = LayerInfo::new(l.name.clone(), LayerKind::Group);
            info.visible = l.visible;
            info.dimmed = !l.visible;
            info.locks = locked(l.locked);
            nodes.push(Node { key, parent: None, info, open: is_open });
            if is_open {
                let mine: Vec<_> = items.iter().filter(|i| i.layer == l.id).cloned().collect();
                push_objects(&doc, open, &mut nodes, &mine, key, l.visible, 1);
            }
        }
        let selected: Vec<Key> = st.selection.items.iter().map(|i| Key::Object(i.0)).collect();
        let lead = selected.last().copied();
        let (layers, active_key) = if selected.is_empty() {
            let k = Key::Layer(active.0);
            (vec![k], Some(k))
        } else {
            (selected, lead)
        };
        let props = lead.and_then(|k| match k {
            Key::Object(id) => doc.item(ItemId(id)).map(|it| Props {
                blend: blend_key(it.blend),
                group: matches!(it.content, Content::Group { .. }),
                opacity: f64::from(it.opacity) * 100.0,
                locked: it.locked,
            }),
            Key::Layer(_) => None,
        });
        let delete_label = if matches!(active_key, Some(Key::Object(_))) { "Delete Object" } else { "Delete Layer" };
        Some(DocTree {
            nodes,
            selection: LayerSelection::new(layers, active_key, LayerPart::Pixels),
            props,
            delete_label: delete_label.to_owned(),
        })
    }
}

fn push_objects(
    doc: &Document,
    open: &std::collections::HashMap<Key, bool>,
    nodes: &mut Vec<Node>,
    items: &[std::sync::Arc<Item>],
    parent: Key,
    layer_visible: bool,
    depth: usize,
) {
    for it in items.iter().rev() {
        let key = Key::Object(it.id.0);
        let expandable = !it.children().is_empty() && it.states.is_empty() && depth <= MAX_DEPTH;
        let is_open = expandable && open.get(&key).copied().unwrap_or(false);
        nodes.push(Node { key, parent: Some(parent), info: object_info(doc, it, layer_visible), open: is_open });
        if is_open {
            push_objects(doc, open, nodes, it.children(), key, layer_visible && !it.hidden, depth + 1);
        }
    }
}

impl DocTree {
    fn node(&self, id: &Key) -> Option<&Node> {
        self.nodes.iter().find(|n| n.key == *id)
    }
}

impl LayerTree for DocTree {
    type Id = Key;

    fn children(&self, parent: Option<&Key>) -> Vec<Key> {
        self.nodes.iter().filter(|n| n.parent.as_ref() == parent).map(|n| n.key).collect()
    }

    fn parent(&self, id: &Key) -> Option<Key> {
        self.node(id).and_then(|n| n.parent)
    }

    fn is_open(&self, id: &Key) -> bool {
        self.node(id).is_some_and(|n| n.open)
    }

    fn effects_open(&self, _: &Key) -> bool {
        false
    }

    fn info(&self, id: &Key) -> LayerInfo {
        self.node(id).map(|n| n.info.clone()).unwrap_or_else(|| LayerInfo::new(String::new(), LayerKind::Object))
    }

    fn selection(&self) -> LayerSelection<Key> {
        self.selection.clone()
    }

    fn sub_rows(&self, _: &Key, _: SubRowGroup) -> Option<SubRows> {
        None
    }

    fn properties(&self) -> Option<LayerProperties> {
        self.props.as_ref().map(|p| {
            let mut out = LayerProperties::new(p.blend.clone());
            out.group = p.group;
            out.opacity = p.opacity;
            out.locks = locked(p.locked);
            out
        })
    }

    fn blend_modes(&self, _group: bool, _current: &str) -> Vec<Entry<String>> {
        BlendMode::ALL.iter().map(|b| Entry::new(blend_key(*b), b.label())).collect()
    }

    fn footer(&self) -> LayersFooterState {
        let any = self.selection.active.is_some();
        let mut footer = LayersFooterState::new(self.delete_label.clone());
        footer.delete_enabled = any;
        footer
    }
}

/// What the panel remembers between passes: the groups and layers the user opened or closed.
#[derive(Clone, Default)]
struct Memory {
    open: std::collections::HashMap<Key, bool>,
}

/// The settled value of an edit: a `Set`, or the end of a gesture.
fn settled<T>(edit: EditEvent<T>) -> Option<T> {
    match edit {
        EditEvent::Set { after, .. } | EditEvent::Commit { after, .. } => Some(after),
        _ => None,
    }
}

fn ids_of(keys: &[Key]) -> Vec<u64> {
    keys.iter()
        .filter_map(|k| match k {
            Key::Object(id) => Some(*id),
            Key::Layer(_) => None,
        })
        .collect()
}

/// The commands that apply `events` to the document `doc`; `tree` is what the panel showed.
pub(crate) fn commands(doc: &Document, tree: &DocTree, memory_open: &mut std::collections::HashMap<Key, bool>, events: Vec<LayersEvent<Key>>) -> Vec<Command> {
    let mut out: Vec<Command> = Vec::new();
    let selected: Vec<u64> = ids_of(&tree.selection.layers);
    for event in events {
        match event {
            LayersEvent::Select(s) => match s.change {
                SelectionChange::Set(keys) => {
                    let ids = ids_of(&keys);
                    if !ids.is_empty() {
                        out.push(("selection.set", json!({"ids": ids})));
                    } else if let Some(Key::Layer(l)) = keys.last() {
                        out.push(("layer.activate", json!({"id": l})));
                    }
                }
                SelectionChange::Toggle(Key::Object(id)) => out.push(("selection.toggle", json!({"id": id}))),
                SelectionChange::Toggle(Key::Layer(l)) => out.push(("layer.activate", json!({"id": l}))),
                SelectionChange::Clear => out.push(("selection.set", json!({"ids": []}))),
                _ => {}
            },
            LayersEvent::Toggle(t) => {
                let Some(on) = settled(t.edit) else { continue };
                for row in t.rows {
                    let LayerRowKey::Layer(key) = row else { continue };
                    let eye = t.column == LayerColumn::Visibility;
                    let current = tree.node(&key).map(|n| if eye { n.info.visible } else { n.info.locks.all });
                    if current == Some(on) {
                        continue;
                    }
                    out.push(match (key, eye) {
                        (Key::Layer(id), true) => ("layer.set", json!({"id": id, "visible": on})),
                        (Key::Layer(id), false) => ("layer.set", json!({"id": id, "locked": on})),
                        (Key::Object(id), true) => ("object.setFlags", json!({"ids": [id], "hidden": !on})),
                        (Key::Object(id), false) => ("object.setFlags", json!({"ids": [id], "locked": on})),
                    });
                }
            }
            LayersEvent::Open(change) => {
                memory_open.insert(change.key, change.open);
            }
            LayersEvent::Rename { layer, text, .. } => out.push(match layer {
                Key::Layer(id) => ("layer.set", json!({"id": id, "name": text})),
                Key::Object(id) => ("object.rename", json!({"id": id, "name": text})),
            }),
            LayersEvent::Properties(p) => {
                use craft_layers::ui::rows::LayerPropertyEdit as E;
                match p {
                    E::Opacity(edit) => {
                        if let Some(v) = settled(edit)
                            && !selected.is_empty()
                        {
                            out.push(("object.opacity", json!({"opacity": (v / 100.0).clamp(0.0, 1.0), "ids": selected})));
                        }
                    }
                    E::Blend(edit) => {
                        if let Some(key) = settled(edit)
                            && let Some(mode) = blend_of(&key)
                            && !selected.is_empty()
                        {
                            let opacity = tree.props.as_ref().map_or(1.0, |p| p.opacity / 100.0);
                            out.push(("object.opacity", json!({"opacity": opacity, "blend": mode_name(mode), "ids": selected})));
                        }
                    }
                    E::Lock { kind: LockKind::All | LockKind::Position, on, .. } if !selected.is_empty() => {
                        out.push(("object.setFlags", json!({"ids": selected, "locked": on})));
                    }
                    _ => {}
                }
            }
            LayersEvent::Drop(edit) => {
                if let Some(LayerDrop::Layers(mv)) = settled(edit) {
                    out.extend(drop_commands(doc, &mv.layers, mv.target, mv.position, mv.copy));
                }
            }
            LayersEvent::Delete(rows) => {
                // The Delete key on rows: objects go through Clear (one undo step), a layer through `layer.delete`.
                let objects: Vec<u64> = rows.iter().filter_map(|r| if let LayerRowKey::Layer(Key::Object(id)) = r { Some(*id) } else { None }).collect();
                if !objects.is_empty() {
                    out.push(("selection.set", json!({"ids": objects})));
                    out.push(("edit.clear", json!({})));
                } else if let Some(LayerRowKey::Layer(Key::Layer(id))) = rows.first() {
                    out.push(("layer.delete", json!({"id": id})));
                }
            }
            LayersEvent::Footer(LayersFooterAction::NewLayer { .. }) => out.push(("layer.new", json!({}))),
            LayersEvent::Footer(LayersFooterAction::NewGroup { .. }) if !selected.is_empty() => out.push(("object.group", json!({"ids": selected}))),
            LayersEvent::Footer(LayersFooterAction::Delete { .. }) => match tree.selection.active {
                Some(Key::Object(_)) => out.push(("edit.clear", json!({}))),
                Some(Key::Layer(id)) => out.push(("layer.delete", json!({"id": id}))),
                None => {}
            },
            _ => {}
        }
    }
    out
}

/// The `object.opacity` `blend` parameter spells a mode the way the engine documents it (lower camel case).
fn mode_name(mode: BlendMode) -> String {
    let s = format!("{mode:?}");
    let mut c = s.chars();
    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or(s)
}

/// A drop of layer or object rows next to `target`.
fn drop_commands(doc: &Document, rows: &[Key], target: Key, position: LayerPosition, copy: bool) -> Vec<Command> {
    if copy {
        return Vec::new(); // Alt-copy is not offered in the prototype.
    }
    let objects = ids_of(rows);
    match (rows.first(), target) {
        // A layer dropped by another layer: its slot in `doc.layers` (0 = top).
        (Some(Key::Layer(id)), Key::Layer(t)) => {
            let from = doc.layers.iter().position(|l| l.id.0 == *id);
            let at = doc.layers.iter().position(|l| l.id.0 == t);
            let (Some(from), Some(at)) = (from, at) else { return Vec::new() };
            let slot = if position == LayerPosition::After { at + 1 } else { at };
            let to = if slot > from { slot - 1 } else { slot };
            vec![("layer.move", json!({"id": id, "to": to}))]
        }
        (Some(Key::Object(_)), Key::Layer(l)) if !objects.is_empty() => {
            vec![("object.reorder", json!({"ids": objects, "layer": l, "index": 0}))]
        }
        (Some(Key::Object(_)), Key::Object(t)) if !objects.is_empty() => {
            let extract = objects.iter().any(|o| doc.find(ItemId(*o)).is_some_and(|loc| loc.path.len() > 1)) && doc.find(ItemId(t)).is_some_and(|loc| loc.path.len() == 1);
            let mut params = match position {
                LayerPosition::Before => json!({"ids": objects, "above": t}),
                _ => json!({"ids": objects, "below": t}),
            };
            if extract {
                params["extract"] = true.into();
            }
            vec![("object.reorder", params)]
        }
        _ => Vec::new(),
    }
}

/// Group and Ungroup under the list: the panel's own footer has New Group but no way back, and a selected group is
/// ungrouped here. Both run the registered commands (`object.group`, `object.ungroup`), so they undo and script like the
/// menu's.
fn group_buttons(app: &mut DesignApp, ui: &mut egui::Ui, tree: &DocTree) {
    let Some(doc) = app.session.active().map(|s| s.doc.clone()) else { return };
    let selected = ids_of(&tree.selection.layers);
    let grouped = selected.iter().any(|id| doc.item(ItemId(*id)).is_some_and(|it| matches!(it.content, Content::Group { .. })));
    let (group_label, ungroup_label) = (super::tr(app, "Group"), super::tr(app, "Ungroup"));
    ui.horizontal(|ui| {
        if ui.add_enabled(selected.len() > 1, egui::Button::new(group_label)).clicked() {
            let _ = app.run("object.group", json!({"ids": selected}));
        }
        if ui.add_enabled(grouped, egui::Button::new(ungroup_label)).clicked() {
            let _ = app.run("object.ungroup", json!({"ids": selected}));
        }
    });
}

/// Draws the panel and runs what the user did through the command registry.
/// Real previews for the rows of placed pictures: the picture itself, decoded from the document's own copy of the
/// file and cut down to the thumbnail size. Everything else (text frames, shapes, groups) has no picture here and the
/// row paints its kind tile, as the layers library does for type and group layers.
struct ItemThumbs {
    doc: std::sync::Arc<Document>,
}

impl craft_ui::primitives::textures::ThumbSource<craft_layers::ui::thumbs::LayerThumb<Key>> for ItemThumbs {
    fn revision(&self, key: &craft_layers::ui::thumbs::LayerThumb<Key>, _request: &craft_ui::primitives::textures::ThumbRequest) -> craft_ui::primitives::textures::Revision {
        let Key::Object(id) = key.layer else { return craft_ui::primitives::textures::Revision::of(&0u8) };
        let graphic = self.doc.item(ItemId(id)).and_then(|it| it.graphic().map(|g| (g.asset.0, g.crop.map(f64::to_bits), self.doc.assets.get(&g.asset).map(|a| a.data.key()))));
        craft_ui::primitives::textures::Revision::of(&(id, graphic))
    }

    fn render(&self, key: &craft_layers::ui::thumbs::LayerThumb<Key>, request: &craft_ui::primitives::textures::ThumbRequest) -> craft_ui::primitives::textures::ThumbRender {
        use craft_ui::primitives::textures::{LoadFailure, LoadedPicture, ThumbRender};
        let Key::Object(id) = key.layer else { return ThumbRender::Blank };
        let Some(asset) = self.doc.item(ItemId(id)).and_then(|it| it.graphic()).and_then(|g| self.doc.assets.get(&g.asset)).cloned() else {
            return ThumbRender::Blank;
        };
        let side = request.side;
        ThumbRender::Later(Box::new(move |_| {
            let bytes = asset.data.load().map_err(|e| LoadFailure::Message(e.to_string()))?;
            let img = image::load_from_memory(&bytes).map_err(|e| LoadFailure::Message(e.to_string()))?.to_rgba8();
            let frame = craft_behavior::PixelSize::new(img.width(), img.height());
            Ok(LoadedPicture::Image(craft_ui::primitives::textures::thumb_image(frame, side, |x, y| img.get_pixel(x.min(img.width() - 1), y.min(img.height() - 1)).0)))
        }))
    }
}

pub(crate) fn show(app: &mut DesignApp, ui: &mut egui::Ui) {
    let Some(uid) = app.session.active().map(|s| (s.uid, s.identity_epoch)) else { return };
    let memory_id = egui::Id::unique(("standard_layers", uid));
    let mut memory: Memory = ui.data(|d| d.get_temp(memory_id)).unwrap_or_default();
    let Some(tree) = DocTree::of(app, &memory.open) else { return };
    let thumbs = craft_ui::primitives::textures::Thumbnails::<craft_layers::ui::thumbs::LayerThumb<Key>>::in_context(
        ui.ctx(),
        "cindrix_layer_thumbs",
        craft_ui::primitives::textures::ThumbnailOptions::new(),
    );
    let Some(source_doc) = app.session.active().map(|s| s.doc.clone()) else { return };
    let source = ItemThumbs { doc: source_doc };
    let output = LayersPanel::new(&Tracked::new(tree.clone())).lock_column(true).thumbnails(&thumbs, &source).show(ui);
    group_buttons(app, ui, &tree);
    let Some(doc) = app.session.active().map(|s| s.doc.clone()) else { return };
    let run = commands(&doc, &tree, &mut memory.open, output.events);
    ui.data_mut(|d| d.insert_temp(memory_id, memory));
    for (id, params) in run {
        let _ = app.run(id, params);
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use craft_behavior::{EditEvent, Mixed};
    use craft_layers::ui::panel::{LayerSelect, LayerToggle};
    use craft_layers::ui::rows::LayerPropertyEdit;
    use serde_json::json;

    use super::*;

    /// A document with `a` below `b` on Layer 1.
    fn scene() -> (DesignApp, u64, u64) {
        let mut app = DesignApp::new_for_panel_tests(designcraft_engine::Session::new(), crate::Services::default());
        app.run("file.new", json!({})).unwrap();
        let frame = |app: &mut DesignApp| app.run("frame.create", json!({"rect": [0, 0, 10, 10]})).unwrap()["id"].as_u64().unwrap();
        let (a, b) = (frame(&mut app), frame(&mut app));
        app.run("selection.set", json!({"ids": []})).unwrap();
        (app, a, b)
    }

    fn tree(app: &DesignApp) -> DocTree {
        let open = HashMap::from([(Key::Layer(app.session.active().unwrap().active_layer.0), true)]);
        DocTree::of(app, &open).unwrap()
    }

    /// What the panel would do for `events`: the commands, run on the app.
    fn apply(app: &mut DesignApp, events: Vec<LayersEvent<Key>>) {
        let tree = tree(app);
        let doc = app.session.active().unwrap().doc.clone();
        for (id, params) in commands(&doc, &tree, &mut HashMap::new(), events) {
            app.run(id, params).unwrap();
        }
    }

    fn item(app: &DesignApp, id: u64) -> Item {
        app.session.active().unwrap().doc.item(ItemId(id)).unwrap().clone()
    }

    fn set<T>(after: T) -> EditEvent<T> {
        EditEvent::set(Mixed::Mixed, after, "test".into(), None)
    }

    fn order(app: &DesignApp) -> Vec<u64> {
        let layer = Key::Layer(app.session.active().unwrap().active_layer.0);
        let tree = tree(app);
        tree.children(Some(&layer)).iter().filter_map(|k| if let Key::Object(id) = k { Some(*id) } else { None }).collect()
    }

    #[test]
    fn the_tree_lists_the_documents_objects_topmost_first_with_their_state() {
        let (mut app, a, b) = scene();
        assert_eq!(order(&app), [b, a], "the later object is on top");
        app.run("object.setFlags", json!({"ids": [a], "hidden": true})).unwrap();
        app.run("object.setFlags", json!({"ids": [b], "locked": true})).unwrap();
        let tree = tree(&app);
        assert!(!tree.info(&Key::Object(a)).visible);
        assert!(tree.info(&Key::Object(b)).locks.all);
        assert!(tree.info(&Key::Object(a)).dimmed);
    }

    #[test]
    fn an_eye_click_hides_the_object_through_one_undo_step() {
        let (mut app, a, _) = scene();
        let toggle = LayerToggle::new(vec![LayerRowKey::Layer(Key::Object(a))], LayerColumn::Visibility, set(false));
        apply(&mut app, vec![LayersEvent::Toggle(toggle)]);
        assert!(item(&app, a).hidden);
        app.run("edit.undo", json!({})).unwrap();
        assert!(!item(&app, a).hidden, "one undo restores it");
    }

    #[test]
    fn selecting_a_row_selects_the_object_on_the_page() {
        let (mut app, a, _) = scene();
        let select = LayerSelect::new(SelectionChange::Set(vec![Key::Object(a)]), None);
        apply(&mut app, vec![LayersEvent::Select(select)]);
        assert_eq!(app.session.active().unwrap().selection.items, [ItemId(a)]);
        assert_eq!(tree(&app).selection().active, Some(Key::Object(a)), "and the panel reports it");
    }

    #[test]
    fn the_opacity_row_changes_the_selected_object_and_undo_restores_it() {
        let (mut app, a, b) = scene();
        app.run("selection.set", json!({"ids": [a]})).unwrap();
        apply(&mut app, vec![LayersEvent::Properties(LayerPropertyEdit::Opacity(set(40.0)))]);
        assert!(item(&app, a).opacity < item(&app, b).opacity, "only the selected object fades");
        assert!((item(&app, a).opacity - 0.4).abs() < 1e-3);
        app.run("edit.undo", json!({})).unwrap();
        assert!((item(&app, a).opacity - 1.0).abs() < 1e-3);
    }

    #[test]
    fn dropping_an_object_above_another_reorders_it_and_undo_puts_it_back() {
        let (mut app, a, b) = scene();
        let doc = app.session.active().unwrap().doc.clone();
        for (id, params) in drop_commands(&doc, &[Key::Object(a)], Key::Object(b), LayerPosition::Before, false) {
            app.run(id, params).unwrap();
        }
        assert_eq!(order(&app), [a, b], "`a` is now on top");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(order(&app), [b, a]);
    }

    #[test]
    fn edits_selection_and_history_carry_across_mode_switches_in_both_directions() {
        let (mut app, a, _) = scene();
        // A 1 x 1 PNG, placed and edited while in Standard Mode.
        let png = designcraft_engine::cmd::base64_decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==");
        let id = app.run("file.place", json!({"base64": designcraft_engine::cmd::base64_encode(&png), "name": "p.png", "x": 0, "y": 0, "width": 100})).unwrap()["id"].as_u64().unwrap();
        app.run("app.standardMode", json!({})).unwrap();
        app.run("selection.set", json!({"ids": [id]})).unwrap();
        app.run("object.imageAdjust", json!({"ids": [id], "contrast": 30, "grayscale": true})).unwrap();
        app.run("image.crop", json!({"ids": [id], "rect": [10, 10, 60, 60]})).unwrap();
        let graphic = |app: &DesignApp| match item(app, id).content {
            Content::Graphic(g) => (g.adjust.clone(), item(app, id).inner_bounds()),
            _ => panic!("not a graphic"),
        };
        let (adjust, window) = graphic(&app);
        assert!(adjust.is_some());

        // Expert Mode shows the same document: the adjustment, the crop, the selection.
        app.run("app.expertMode", json!({})).unwrap();
        assert_eq!(graphic(&app), (adjust.clone(), window), "no conversion, nothing lost");
        assert_eq!(app.session.active().unwrap().selection.items, [ItemId(id)], "the selection carries over");

        // The history is one history: Expert Mode undoes what Standard Mode did, and back.
        app.run("edit.undo", json!({})).unwrap();
        assert_ne!(graphic(&app).1, window, "undo reverses the crop made in Standard Mode");
        assert_eq!(graphic(&app).0, adjust, "and only the crop");
        app.run("app.standardMode", json!({})).unwrap();
        app.run("edit.redo", json!({})).unwrap();
        assert_eq!(graphic(&app), (adjust, window), "redo in Standard Mode restores what Expert Mode undid");
        assert!(!item(&app, a).hidden);
        assert_eq!(app.ui.standard_mode, Some(true), "and the mode last used is the one remembered");
    }

    #[test]
    fn rows_show_effects_fades_clips_and_image_adjustments_as_indicators() {
        let (mut app, a, b) = scene();
        let plain = tree(&app).info(&Key::Object(a));
        assert!(!plain.has_effects && plain.masks.is_empty() && plain.description.is_none(), "an untouched object has no indicators");
        app.run("selection.set", json!({"ids": [a]})).unwrap();
        app.run("object.dropShadow", json!({"on": true})).unwrap();
        app.run("object.gradientFeather", json!({"ids": [a], "from": [0, 0], "to": [10, 0]})).unwrap();
        let info = tree(&app).info(&Key::Object(a));
        assert!(info.has_effects && info.effect_kinds.contains(&craft_layers::ui::filter::EffectKind::DropShadow), "fx indicator: {info:?}");
        assert!(info.masks.iter().any(|m| m.part == LayerPart::LayerMask), "a gradient fade shows as a mask");
        assert!(!tree(&app).info(&Key::Object(b)).has_effects, "and only on the object that has it");
        // Turning the effect off takes the indicator away again: the row reads the document, it keeps no state.
        app.run("object.dropShadow", json!({"on": false})).unwrap();
        assert!(!tree(&app).info(&Key::Object(a)).has_effects);
    }

    #[test]
    fn an_adjusted_image_row_says_so_and_goes_back_when_the_adjustments_are_reset() {
        let (mut app, _, _) = scene();
        // A 1 x 1 PNG.
        let png = designcraft_engine::cmd::base64_decode("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==");
        let placed = app.run("file.place", json!({"base64": designcraft_engine::cmd::base64_encode(&png), "name": "p.png", "x": 0, "y": 0, "width": 50})).unwrap();
        let id = placed["id"].as_u64().unwrap();
        app.run("object.imageAdjust", json!({"ids": [id], "exposure": 1.0})).unwrap();
        let info = tree(&app).info(&Key::Object(id));
        assert!(info.has_effects && info.description.as_deref().is_some_and(|d| d.contains("adjust")), "{info:?}");
        app.run("object.imageAdjust", json!({"ids": [id], "reset": true})).unwrap();
        assert!(!tree(&app).info(&Key::Object(id)).has_effects);
    }

    #[test]
    fn several_rows_select_group_and_ungroup_through_the_commands_and_undo() {
        let (mut app, a, b) = scene();
        let select = LayerSelect::new(SelectionChange::Set(vec![Key::Object(a), Key::Object(b)]), None);
        apply(&mut app, vec![LayersEvent::Select(select)]);
        assert_eq!(app.session.active().unwrap().selection.items.len(), 2, "both rows select both objects");
        // The footer's New Group button runs `object.group` over the selection (`commands`); the button itself can't be built here.
        app.run("object.group", json!({"ids": [a, b]})).unwrap();
        let top = order(&app);
        assert_eq!(top.len(), 1, "the two objects are one group now: {top:?}");
        let g = top[0];
        assert!(matches!(item(&app, g).content, Content::Group { .. }));
        assert_eq!(tree(&app).info(&Key::Object(g)).kind, LayerKind::Group, "the row is a group, not a layer or a plain object");
        app.run("selection.set", json!({"ids": [g]})).unwrap();
        app.run("object.ungroup", json!({"ids": [g]})).unwrap();
        assert_eq!(order(&app).len(), 2, "ungrouped, the members are back as objects");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(order(&app), [g], "one undo regroups");
    }

    #[test]
    fn the_delete_key_removes_the_selected_rows_in_one_undo_step() {
        let (mut app, a, b) = scene();
        app.run("selection.set", json!({"ids": [a]})).unwrap();
        apply(&mut app, vec![LayersEvent::Delete(vec![LayerRowKey::Layer(Key::Object(a))])]);
        assert_eq!(order(&app), [b], "`a` is gone, `b` is not");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(order(&app), [b, a], "and one undo brings it back where it was");
    }

    #[test]
    fn renaming_a_row_renames_the_object_and_undo_restores_the_name() {
        let (mut app, a, _) = scene();
        let before = tree(&app).info(&Key::Object(a)).name;
        apply(&mut app, vec![LayersEvent::rename(Key::Object(a), "Hero art")]);
        assert_eq!(tree(&app).info(&Key::Object(a)).name, "Hero art");
        app.run("edit.undo", json!({})).unwrap();
        assert_eq!(tree(&app).info(&Key::Object(a)).name, before);
    }

    #[test]
    fn switching_modes_changes_the_layout_and_leaves_the_document_alone() {
        let (mut app, a, _) = scene();
        let before = app.session.active().unwrap().doc.clone();
        app.run("app.standardMode", json!({})).unwrap();
        assert!(app.ui.standard.mode);
        app.run("app.expertMode", json!({})).unwrap();
        assert!(!app.ui.standard.mode);
        assert!(std::sync::Arc::ptr_eq(&before, &app.session.active().unwrap().doc), "same document, no edit, no undo step");
        assert!(!item(&app, a).hidden);
    }
}
