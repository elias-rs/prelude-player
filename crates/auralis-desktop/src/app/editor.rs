//! Tela "Editar playlist". Trabalha num rascunho: a playlist só muda ao salvar.

use super::{row, with, State, Undo, CLASSIC};
use crate::ui::{App, EditCover, View};
use auralis_core::library::Draft;
use auralis_core::{Order, PlaylistCover, TrackId};
use slint::{ModelRc, SharedString, VecModel};
use std::collections::HashSet;
use std::rc::Rc;

/// Capas oferecidas para escolha, além da automática e da foto.
const MAX_CHOICES: usize = 24;
const MAX_NAME: usize = 60;

#[derive(Default)]
pub(super) struct Editing {
    /// `None` = playlist nova.
    id: Option<u64>,
    cover: Option<PlaylistCover>,
    /// O que cada capa da tela representa.
    choices: Vec<Option<PlaylistCover>>,
    back: View,
}

impl State {
    fn edit_new(&mut self) {
        self.start_edit(None, SharedString::new(), Vec::new(), None);
    }

    fn edit_open(&mut self) {
        let Some(id) = self.open_playlist else { return };
        let found = {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            lib.playlist(id).map(|p| (SharedString::from(&p.name), lib.playlist_tracks(id), p.cover.clone()))
        };
        if let Some((name, ids, cover)) = found {
            self.start_edit(Some(id), name, ids, cover);
        }
    }

    fn start_edit(&mut self, id: Option<u64>, name: SharedString, ids: Vec<TrackId>, cover: Option<PlaylistCover>) {
        let app = self.api();
        let back = match app.get_view() {
            View::Edit => return,
            View::Detail => View::Detail,
            _ => View::Library,
        };
        app.set_edit_name(name);
        app.set_edit_is_new(id.is_none());
        app.set_adding(false);
        app.set_menu_open(false);
        self.edit_list.set(ids);
        self.editing = Editing { id, cover, choices: Vec::new(), back };
        self.refresh_edit();
        self.api().set_view(View::Edit);
    }

    /// Contagem e capas, que dependem das músicas do rascunho.
    fn refresh_edit(&mut self) {
        let ids = self.edit_list.ids();
        let mut choices = vec![None];
        let mut rows = Vec::new();
        {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            let row = |name: &str, keys: &[String], chosen, photo| {
                let cover = self.thumbs.small(keys);
                EditCover {
                    name: name.into(),
                    has_cover: cover.is_some(),
                    cover: cover.unwrap_or_default(),
                    chosen,
                    photo,
                }
            };
            let chosen_key = match &self.editing.cover {
                Some(PlaylistCover::Track(t)) => lib.get(*t).and_then(|t| t.cover.clone()),
                _ => None,
            };
            let photo = match &self.editing.cover {
                Some(PlaylistCover::Photo(key)) => Some(key.clone()),
                _ => None,
            };
            rows.push(row("Automática", &lib.covers(&ids), chosen_key.is_none() && photo.is_none(), false));
            let mut seen = HashSet::new();
            for track in ids.iter().filter_map(|id| lib.get(*id)) {
                let Some(key) = track.cover.as_ref().filter(|k| seen.insert(k.as_str())) else { continue };
                rows.push(row(&track.album, std::slice::from_ref(key), chosen_key.as_ref() == Some(key), false));
                choices.push(Some(PlaylistCover::Track(track.id)));
                if seen.len() == MAX_CHOICES {
                    break;
                }
            }
            rows.push(row(if photo.is_some() { "Trocar foto" } else { "Foto" }, photo.as_slice(), photo.is_some(), true));
        }
        self.editing.choices = choices;
        let app = self.api();
        app.set_edit_count(ids.len() as i32);
        app.set_edit_covers(ModelRc::from(Rc::new(VecModel::from(rows))));
    }

    fn edit_cover(&mut self, choice: usize) {
        if let Some(cover) = self.editing.choices.get(choice) {
            self.editing.cover = cover.clone();
            return self.refresh_edit();
        }
        // A última é a foto: a janela de escolha é do sistema.
        let covers = self.covers.clone();
        let _ = slint::spawn_local(async move {
            let picked = rfd::AsyncFileDialog::new()
                .set_title("Escolha a foto da capa")
                .add_filter("Imagens", &["jpg", "jpeg", "png"])
                .pick_file()
                .await;
            let Some(file) = picked else { return };
            let key = covers.add_photo(&file.read().await);
            with(move |s| match key {
                Some(key) if s.api().get_view() == View::Edit => {
                    s.editing.cover = Some(PlaylistCover::Photo(key));
                    s.refresh_edit();
                }
                Some(_) => {}
                None => s.notify("Não consegui abrir essa imagem"),
            });
        });
    }

    fn edit_save(&mut self) {
        let name: String = self.api().get_edit_name().trim().chars().take(MAX_NAME).collect();
        let draft = Draft { name, tracks: self.edit_list.ids(), cover: self.editing.cover.take() };
        let id = self.catalog.borrow_mut().library.save_playlist(self.editing.id, draft);
        self.refresh_playlists();
        self.open_playlist_id(id);
        self.undo = Undo::Playlists;
        self.notify_with("Playlist salva", "Desfazer");
        self.save_later();
    }

    fn edit_cancel(&mut self) {
        self.api().set_view(self.editing.back);
        self.refresh_view();
        self.ui.invoke_focus_keys();
    }

    /// As músicas da biblioteca que combinam com o filtro.
    fn pick_filter(&mut self, query: &str) {
        let ids = {
            let catalog = self.catalog.borrow();
            let lib = &catalog.library;
            if query.trim().is_empty() { lib.sorted(lib.all_ids(), Order::Title) } else { lib.search(query) }
        };
        self.api().set_pick_count(ids.len() as i32);
        self.pick_list.set(ids);
        self.pick_list.mark(self.edit_list.ids().into_iter().collect());
    }

    fn pick_toggle(&mut self, row: usize) {
        let Some(id) = self.pick_list.id(row) else { return };
        let mut ids = self.edit_list.ids();
        if self.pick_list.toggle_mark(id) {
            ids.push(id);
        } else {
            ids.retain(|t| *t != id);
        }
        self.edit_list.set(ids);
        self.refresh_edit();
    }
}

pub(super) fn connect(app: &App<'_>) {
    app.on_edit_new(|| with(State::edit_new));
    app.on_edit_open(|| {
        with(|s| {
            s.edit_open();
            s.pick_filter("");
        });
    });
    app.on_edit_save(|| with(State::edit_save));
    app.on_edit_cancel(|| with(State::edit_cancel));
    app.on_edit_cover(move |i| with(move |s| s.edit_cover(row(i))));
    app.on_edit_move(|from, to| with(move |s| s.edit_list.shift(row(from), row(to))));
    app.on_edit_remove(move |i| {
        with(move |s| {
            s.edit_list.remove(row(i));
            s.refresh_edit();
        });
    });
    app.on_pick_filter(|q| with(move |s| s.pick_filter(&q)));
    app.on_pick_toggle(move |i| with(move |s| s.pick_toggle(row(i))));
    app.on_close_detail(|| {
        with(|s| {
            // No Clássico, a busca que levou até aqui continua escrita no campo.
            let searching = s.settings.visual() == CLASSIC && !s.api().get_query().is_empty();
            s.open_view(if searching { View::Search } else { View::Library });
        });
    });
}
