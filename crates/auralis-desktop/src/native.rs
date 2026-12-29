//! O que só o Windows oferece: tema do sistema, barra de título, botões na
//! miniatura da barra de tarefas, atalhos globais e a identidade do app.

/// Pedidos que chegam do Windows, com o Prelude na frente ou não.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Ask {
    Toggle,
    Next,
    Prev,
    Louder,
    Quieter,
    Shuffle(bool),
    Repeat(auralis_core::Repeat),
}

#[cfg(not(windows))]
mod other {
    use std::ffi::c_void;
    pub fn dark_theme() -> Option<bool> {
        None
    }
    pub fn dress(_: *mut c_void, _: bool) {}
    pub fn identify() {}
    pub fn listen(_: *mut c_void, _: impl Fn(super::Ask) + 'static) {}
    pub fn come_forward(_: *mut c_void) {}
    pub fn default_apps() {}
    pub fn thumb_playing(_: *mut c_void, _: bool) {}
    pub fn global_keys(_: *mut c_void, _: bool) -> Vec<&'static str> {
        Vec::new()
    }
    pub fn open_site(_: &str) {}
    pub fn copy_text(_: *mut c_void, _: &str) -> bool {
        false
    }
    pub fn windhawk_installed() -> bool {
        false
    }
    /// O MPRIS da souvlaki não oferece aleatório e repetir.
    pub struct MediaPanel;
    impl MediaPanel {
        pub fn new(_: *mut c_void, _: impl Fn(super::Ask) + Copy + Send + 'static) -> Option<Self> {
            None
        }
        pub fn forget_cover(&self) {}
        pub fn show(&self, _: bool, _: auralis_core::Repeat, _: f32) {}
    }
}
#[cfg(not(windows))]
pub use other::*;

#[cfg(windows)]
pub use win::*;

#[cfg(windows)]
#[allow(unsafe_code)]
mod win {
    use super::Ask;
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use auralis_core::Repeat;
    use windows::core::{factory, w, Ref, HSTRING, PCWSTR};
    use windows::Foundation::TypedEventHandler;
    use windows::Storage::Streams::RandomAccessStreamReference;
    use windows::Media::{
        AutoRepeatModeChangeRequestedEventArgs, MediaPlaybackAutoRepeatMode, ShuffleEnabledChangeRequestedEventArgs,
        SystemMediaTransportControls,
    };
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;
    use windows::Win32::System::WinRT::ISystemMediaTransportControlsInterop;
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_DOWN, VK_LEFT, VK_RIGHT, VK_SPACE,
        VK_UP,
    };
    use windows::Win32::UI::Shell::{
        DefSubclassProc, ITaskbarList3, SetCurrentProcessExplicitAppUserModelID, SetWindowSubclass, ShellExecuteW,
        TaskbarList, THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIcon, DestroyIcon, RegisterWindowMessageW, SetForegroundWindow, HICON, SW_SHOWNORMAL, WM_COMMAND, WM_HOTKEY,
    };

    /// O mesmo nome vai no atalho do Menu Iniciar: é como o Windows liga a janela,
    /// o painel de mídia e o ícone.
    const APP_ID: PCWSTR = w!("PreludePlayer.Prelude");

    fn personalize(name: PCWSTR) -> Option<u32> {
        let (mut value, mut size) = (0u32, size_of::<u32>() as u32);
        // SAFETY: `value` tem os 4 bytes que `size` anuncia, e os textos são constantes.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                name,
                RRF_RT_REG_DWORD,
                None,
                Some((&raw mut value).cast()),
                Some(&raw mut size),
            )
        };
        status.is_ok().then_some(value)
    }

    /// O tema dos aplicativos nas configurações do Windows. `None` = não dá para saber.
    pub fn dark_theme() -> Option<bool> {
        personalize(w!("AppsUseLightTheme")).map(|light| light == 0)
    }

    /// Barra de título clara ou escura.
    pub fn dress(window: *mut c_void, dark: bool) {
        let value = i32::from(dark);
        // SAFETY: `window` é a janela do próprio app e `value` é um i32 local vivo.
        // Windows antigos só devolvem um erro, que não importa aqui.
        let _ = unsafe {
            DwmSetWindowAttribute(HWND(window), DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const value).cast(), 4)
        };
    }

    /// Chamar antes de criar a janela.
    pub fn identify() {
        // SAFETY: texto constante terminado em zero.
        let _ = unsafe { SetCurrentProcessExplicitAppUserModelID(APP_ID) };
    }

    struct Hook {
        ask: Box<dyn Fn(Ask)>,
        taskbar: Option<ITaskbarList3>,
        /// O Windows avisa quando o botão da barra de tarefas nasce, inclusive
        /// depois que o Explorer reinicia.
        born: u32,
    }

    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
        static PLAYING: Cell<bool> = const { Cell::new(false) };
    }

    /// Passa a ouvir os botões da miniatura e os atalhos globais da janela.
    pub fn listen(window: *mut c_void, ask: impl Fn(Ask) + 'static) {
        let window = HWND(window);
        // SAFETY: chamado na thread da janela, que já iniciou o COM (winit usa OLE).
        // Se a criação falhar, só não há botões na miniatura.
        let (taskbar, born) = unsafe {
            let taskbar = CoCreateInstance::<_, ITaskbarList3>(&TaskbarList, None, CLSCTX_INPROC_SERVER).ok();
            (taskbar.filter(|t| t.HrInit().is_ok()), RegisterWindowMessageW(w!("TaskbarButtonCreated")))
        };
        HOOK.set(Some(Hook { ask: Box::new(ask), taskbar, born }));
        // SAFETY: `subclass` segue a assinatura exigida e fica ligada enquanto a janela existir;
        // o estado dela mora nesta mesma thread.
        let _ = unsafe { SetWindowSubclass(window, Some(subclass), 1, 0) };
        thumb_buttons(window, true);
    }

    unsafe extern "system" fn subclass(
        window: HWND, message: u32, w: WPARAM, l: LPARAM, _: usize, _: usize,
    ) -> LRESULT {
        // Um pânico aqui atravessaria código do Windows e fecharia o app: nada de unwrap.
        let mut ask = None;
        if message == WM_HOTKEY {
            ask = GLOBAL.iter().find(|g| g.0 as usize == w.0).map(|g| g.3);
        } else if message == WM_COMMAND && (w.0 >> 16) as u32 == THBN_CLICKED {
            ask = [Ask::Prev, Ask::Toggle, Ask::Next].get((w.0 & 0xffff).wrapping_sub(BUTTONS)).copied();
        } else if HOOK.with(|h| h.try_borrow().is_ok_and(|h| h.as_ref().is_some_and(|h| h.born == message))) {
            thumb_buttons(window, true);
        }
        if let Some(ask) = ask {
            HOOK.with(|h| {
                if let Ok(hook) = h.try_borrow() {
                    if let Some(hook) = hook.as_ref() {
                        (hook.ask)(ask);
                    }
                }
            });
            return LRESULT(0);
        }
        // SAFETY: repassa a mensagem recebida, sem mudar nada.
        unsafe { DefSubclassProc(window, message, w, l) }
    }

    const BUTTONS: usize = 700;

    /// Anterior, tocar/pausar e próxima na miniatura da barra de tarefas.
    fn thumb_buttons(window: HWND, create: bool) {
        let ink = if personalize(w!("SystemUsesLightTheme")) == Some(1) { 0x00 } else { 0xff };
        let playing = PLAYING.get();
        let middle = if playing { Glyph::Pause } else { Glyph::Play };
        let parts = [(Glyph::Prev, "Anterior"), (middle, if playing { "Pausar" } else { "Tocar" }), (Glyph::Next, "Próxima")];
        let buttons = std::array::from_fn::<_, 3, _>(|i| {
            let mut tip = [0u16; 260];
            for (slot, unit) in tip.iter_mut().zip(parts[i].1.encode_utf16()) {
                *slot = unit;
            }
            THUMBBUTTON {
                dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS,
                iId: (BUTTONS + i) as u32,
                hIcon: icon(parts[i].0, ink),
                szTip: tip,
                dwFlags: THBF_ENABLED,
                ..Default::default()
            }
        });
        HOOK.with(|h| {
            let Ok(hook) = h.try_borrow() else { return };
            let Some(bar) = hook.as_ref().and_then(|h| h.taskbar.as_ref()) else { return };
            // SAFETY: `buttons` vive até o fim da chamada, e o Windows copia os ícones.
            unsafe {
                if create {
                    let _ = bar.ThumbBarAddButtons(window, &buttons);
                } else {
                    let _ = bar.ThumbBarUpdateButtons(window, &buttons);
                }
            }
        });
        for button in buttons {
            // SAFETY: ícones criados logo acima, já copiados.
            let _ = unsafe { DestroyIcon(button.hIcon) };
        }
    }

    pub fn thumb_playing(window: *mut c_void, playing: bool) {
        if PLAYING.replace(playing) != playing {
            thumb_buttons(HWND(window), false);
        }
    }

    #[derive(Clone, Copy)]
    enum Glyph {
        Prev,
        Play,
        Pause,
        Next,
    }

    /// Desenha o símbolo em 32 x 32, suavizando com 4 amostras por ponto.
    fn icon(glyph: Glyph, ink: u8) -> HICON {
        const N: usize = 32;
        // Triângulo apontando para a direita, entre `a` e `b` na horizontal
        let arrow = |x: f32, y: f32, a: f32, b: f32| x >= a && (y - 16.0).abs() <= 10.0 * (b - x) / (b - a);
        let inside = |x: f32, y: f32| match glyph {
            Glyph::Play => arrow(x, y, 9.0, 26.0),
            Glyph::Pause => (y - 16.0).abs() <= 10.0 && ((8.5..=13.5).contains(&x) || (18.5..=23.5).contains(&x)),
            Glyph::Next => arrow(x, y, 7.0, 21.0) || ((y - 16.0).abs() <= 10.0 && (22.0..=25.0).contains(&x)),
            Glyph::Prev => arrow(32.0 - x, y, 7.0, 21.0) || ((y - 16.0).abs() <= 10.0 && (7.0..=10.0).contains(&x)),
        };
        let mut pixels = [0u8; N * N * 4];
        for (i, px) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let (x, y) = ((i % N) as f32, (i / N) as f32);
            let hits = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
            let hits = hits.iter().filter(|(dx, dy)| inside(x + dx, y + dy)).count();
            px.copy_from_slice(&[ink, ink, ink, (hits * 255 / 4) as u8]);
        }
        let mask = [0u8; N * N / 8];
        // SAFETY: os dois blocos têm o tamanho de 32 x 32 em 1 e em 32 bits, e vivem durante a chamada.
        unsafe { CreateIcon(None, N as i32, N as i32, 1, 32, mask.as_ptr(), pixels.as_ptr()) }.unwrap_or_default()
    }

    /// (número, tecla, nome mostrado, pedido); todos com Ctrl+Alt.
    const GLOBAL: [(i32, u16, &str, Ask); 5] = [
        (801, VK_SPACE.0, "Ctrl+Alt+Espaço", Ask::Toggle),
        (802, VK_RIGHT.0, "Ctrl+Alt+→", Ask::Next),
        (803, VK_LEFT.0, "Ctrl+Alt+←", Ask::Prev),
        (804, VK_UP.0, "Ctrl+Alt+↑", Ask::Louder),
        (805, VK_DOWN.0, "Ctrl+Alt+↓", Ask::Quieter),
    ];

    /// Liga ou desliga os atalhos que valem com outro programa na frente.
    /// Devolve os que outro programa já usa.
    pub fn global_keys(window: *mut c_void, on: bool) -> Vec<&'static str> {
        let window = Some(HWND(window));
        let mut taken = Vec::new();
        for (id, key, name, _) in GLOBAL {
            // SAFETY: `window` pertence a esta thread; ligar de novo ou desligar o que
            // não está ligado só devolve erro.
            unsafe {
                let _ = UnregisterHotKey(window, id);
                if on && RegisterHotKey(window, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, key.into()).is_err() {
                    taken.push(name);
                }
            }
        }
        taken
    }

    /// Traz a janela para a frente das outras.
    pub fn come_forward(window: *mut c_void) {
        // SAFETY: `window` é a janela do próprio app. Se o Windows não deixar, ela pisca na barra.
        let _ = unsafe { SetForegroundWindow(HWND(window)) };
    }

    /// Configurações do Windows, na parte em que se escolhe quem abre cada formato.
    pub fn default_apps() {
        open_site("ms-settings:defaultapps?registeredAppUser=Prelude%20Player");
    }

    /// Abre uma página no navegador da pessoa.
    pub fn open_site(url: &str) {
        let url = HSTRING::from(url);
        // SAFETY: textos vivos durante a chamada.
        unsafe { ShellExecuteW(None, w!("open"), &url, None, None, SW_SHOWNORMAL) };
    }

    /// Põe um texto na área de transferência.
    pub fn copy_text(window: *mut c_void, text: &str) -> bool {
        let units: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: o bloco tem o tamanho exato de `units`; se o Windows aceitar, passa a ser
        // dele, e se não, é devolvido aqui.
        unsafe {
            if OpenClipboard(Some(HWND(window))).is_err() {
                return false;
            }
            let done = EmptyClipboard().is_ok()
                && GlobalAlloc(GMEM_MOVEABLE, units.len() * 2).is_ok_and(|block| {
                    let to = GlobalLock(block).cast::<u16>();
                    if to.is_null() {
                        let _ = GlobalFree(Some(block));
                        return false;
                    }
                    to.copy_from_nonoverlapping(units.as_ptr(), units.len());
                    let _ = GlobalUnlock(block);
                    let taken = SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(block.0))).is_ok();
                    if !taken {
                        let _ = GlobalFree(Some(block));
                    }
                    taken
                });
            let _ = CloseClipboard();
            done
        }
    }

    /// O que a souvlaki não leva ao painel de mídia: aleatório, repetir e velocidade.
    pub struct MediaPanel(SystemMediaTransportControls);

    impl MediaPanel {
        pub fn new(window: *mut c_void, ask: impl Fn(Ask) + Copy + Send + 'static) -> Option<Self> {
            let interop = factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>().ok()?;
            // SAFETY: `window` é a janela do app; o Windows devolve os mesmos controles que a souvlaki usa.
            let controls: SystemMediaTransportControls = unsafe { interop.GetForWindow(HWND(window)) }.ok()?;
            let shuffle = TypedEventHandler::new(move |_, args: Ref<ShuffleEnabledChangeRequestedEventArgs>| {
                ask(Ask::Shuffle(args.ok()?.RequestedShuffleEnabled()?));
                Ok(())
            });
            let repeat = TypedEventHandler::new(move |_, args: Ref<AutoRepeatModeChangeRequestedEventArgs>| {
                ask(Ask::Repeat(match args.ok()?.RequestedAutoRepeatMode()? {
                    MediaPlaybackAutoRepeatMode::Track => Repeat::One,
                    MediaPlaybackAutoRepeatMode::List => Repeat::All,
                    _ => Repeat::Off,
                }));
                Ok(())
            });
            controls.ShuffleEnabledChangeRequested(&shuffle).ok()?;
            controls.AutoRepeatModeChangeRequested(&repeat).ok()?;
            Some(Self(controls))
        }

        /// A souvlaki só troca a capa; sem isto, uma música sem capa mostraria a da anterior.
        pub fn forget_cover(&self) {
            if let Ok(display) = self.0.DisplayUpdater() {
                let _ = display.SetThumbnail(None::<&RandomAccessStreamReference>);
            }
        }

        pub fn show(&self, shuffle: bool, repeat: Repeat, rate: f32) {
            let mode = match repeat {
                Repeat::One => MediaPlaybackAutoRepeatMode::Track,
                Repeat::All => MediaPlaybackAutoRepeatMode::List,
                Repeat::Off => MediaPlaybackAutoRepeatMode::None,
            };
            let _ = self.0.SetShuffleEnabled(shuffle);
            let _ = self.0.SetAutoRepeatMode(mode);
            let _ = self.0.SetPlaybackRate(rate.into());
        }
    }

    pub fn windhawk_installed() -> bool {
        ["ProgramFiles", "ProgramW6432"]
            .iter()
            .filter_map(std::env::var_os)
            .any(|dir| std::path::Path::new(&dir).join("Windhawk").join("windhawk.exe").is_file())
    }
}
