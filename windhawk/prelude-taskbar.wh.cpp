// ==WindhawkMod==
// @id              prelude-taskbar
// @name            Prelude na barra de tarefas
// @description     Mostra a música do Prelude Player na barra de tarefas: capa, título, controles e ondas
// @version         1.2
// @author          Prelude Player
// @include         windhawk.exe
// @compilerOptions -lole32 -loleaut32 -lruntimeobject -lgdi32 -lgdiplus -lshell32 -lshlwapi -luser32 -ladvapi32 -ldwmapi
// ==/WindhawkMod==

// ==WindhawkModReadme==
/*
# Prelude na barra de tarefas

Capa, título, artista, anterior, tocar/pausar, próxima e as ondas nas cores da
capa, na barra de tarefas do Windows 11.

* Aparece com o **Prelude Player** aberto. Clique na capa para abrir o app.
* Pode ser desligado em *Ajustes* dentro do próprio Prelude.
* Roda em um processo só dele: não mexe no Explorer. Se algo der errado aqui, a
  barra de tarefas continua funcionando.
* Não usa a internet. A música e os comandos vêm do painel de mídia do Windows.
* Nas opções dá para escolher o estilo **Completo** ou o **Compacto**.
* Some quando um vídeo, jogo ou apresentação ocupa a **tela cheia**, em qualquer app.
* Em *Outros reprodutores* dá para **esconder** o Prelude quando outro app começa a
  tocar, ou **mostrar** a música ou o vídeo desse outro app, com os mesmos botões.
* Se cobrir ícones da barra, use o Compacto ou mude o lado, a largura ou a distância.
*/
// ==/WindhawkModReadme==

// ==WindhawkModSettings==
/*
- estilo: completo
  $name: Estilo
  $description: O compacto mostra só a capa, os botões e um fio com as ondas embaixo deles
  $options:
  - completo: Completo (capa, título, botões e ondas)
  - compacto: Compacto (capa e botões)
- lado: direita
  $name: Lado
  $options:
  - direita: Perto do relógio
  - esquerda: No canto esquerdo
- distancia: 8
  $name: Distância da borda
  $description: Em pixels, a partir do relógio ou do canto esquerdo
- largura: 420
  $name: Largura
  $description: Em pixels, de 200 a 700. Só no estilo completo
- ondas: true
  $name: Mostrar as ondas
- esconder: true
  $name: Esconder sem música
  $description: Some também quando a música está pausada há mais de 5 minutos
- telacheia: true
  $name: Esconder em tela cheia
  $description: Some quando um vídeo, jogo ou apresentação de qualquer app ocupa a tela toda
- outros: ignorar
  $name: Outros reprodutores
  $description: O que fazer quando outro app (navegador, player de vídeo...) está tocando e o Prelude não
  $options:
  - ignorar: Ignorar (só o Prelude aparece)
  - esconder: Esconder enquanto o outro app toca
  - mostrar: Mostrar o que o outro app está tocando
- monitores: false
  $name: Em todos os monitores
*/
// ==/WindhawkModSettings==

#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <objidl.h>
#include <shellapi.h>
#include <shlobj.h>
#include <shlwapi.h>

#include <algorithm>
#include <atomic>
#include <chrono>
#include <cmath>
#include <condition_variable>
#include <fstream>
#include <functional>
#include <memory>
#include <mutex>
#include <string>
#include <thread>
#include <vector>

namespace Gdiplus {
using std::max;
using std::min;
}  // namespace Gdiplus
#include <gdiplus.h>
#include <dwmapi.h>
#include <propsys.h>

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.Media.Control.h>
#include <winrt/Windows.Storage.Streams.h>

namespace {

using Clock = std::chrono::steady_clock;
using namespace std::chrono_literals;
namespace media = winrt::Windows::Media::Control;

// ---------- Opções ----------

enum class Others { ignore, hide, show };

struct Options {
    bool compact = false;
    bool right = true;
    int gap = 8;
    int width = 420;
    bool waves = true;
    bool hide = true;
    bool every = false;
    bool fullscreen = true;
    Others others = Others::ignore;
};

// ---------- O que o Prelude está tocando ----------

struct Music {
    bool open = false;
    bool playing = false;
    std::wstring title, artist;
    double position = 0;  // segundos, no instante `at`
    double length = 0;
    double rate = 1;
    Clock::time_point at = Clock::now();
    Clock::time_point changed = Clock::now();  // última vez que tocou ou pausou
    std::vector<BYTE> cover;
    unsigned coverId = 0;
    COLORREF tones[4] = {RGB(47, 233, 207), RGB(184, 92, 255), RGB(141, 243, 228), RGB(47, 197, 233)};
    bool show = true;  // escolha feita nos Ajustes do Prelude
    bool away = false;    // outro app toca e a opção é esconder
    std::wstring source;  // de quem é a música; vazio = Prelude
};

constexpr COLORREF BRAND[4] = {RGB(47, 233, 207), RGB(184, 92, 255), RGB(141, 243, 228), RGB(47, 197, 233)};

enum class Order { none, toggle, next, prev };

std::mutex g_lock;  // protege g_music, g_options e g_orders
Music g_music;
Options g_options;
std::vector<Order> g_orders;
std::condition_variable g_wake;
std::atomic<bool> g_stop{false};
std::thread g_reader, g_painter;
std::atomic<DWORD> g_painterId{0};

constexpr UINT WM_REFRESH = WM_APP + 1;

void refresh() {
    if (DWORD id = g_painterId) PostThreadMessageW(id, WM_REFRESH, 0, 0);
}

// ---------- Leitura do painel de mídia (em uma thread só para isso) ----------

/// Espera uma operação do Windows sem ficar presa: o outro lado pode ter fechado.
template <typename T>
auto finish(T const& operation) {
    if (operation.wait_for(3s) != winrt::Windows::Foundation::AsyncStatus::Completed) {
        operation.Cancel();
        throw winrt::hresult_error(E_ABORT);
    }
    return operation.GetResults();
}

bool isPrelude(std::wstring_view id) {
    return id == L"PreludePlayer.Prelude" || id.find(L"prelude-player.exe") != std::wstring_view::npos;
}

bool isPlaying(media::GlobalSystemMediaTransportControlsSession const& session) {
    auto info = session.GetPlaybackInfo();
    return info && info.PlaybackStatus() == media::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
}

std::vector<BYTE> readCover(winrt::Windows::Storage::Streams::IRandomAccessStreamReference const& reference) {
    std::vector<BYTE> bytes;
    if (!reference) return bytes;
    auto stream = finish(reference.OpenReadAsync());
    auto size = stream.Size();
    if (size == 0 || size > 8 * 1024 * 1024) return bytes;
    winrt::Windows::Storage::Streams::DataReader reader(stream);
    auto loaded = finish(reader.LoadAsync(static_cast<uint32_t>(size)));
    bytes.resize(loaded);
    reader.ReadBytes(bytes);
    return bytes;
}

/// O Prelude grava só isto: se deve aparecer e as 4 cores da capa.
std::wstring filePath() {
    wchar_t folder[MAX_PATH];
    if (FAILED(SHGetFolderPathW(nullptr, CSIDL_APPDATA, nullptr, 0, folder))) return {};
    return std::wstring(folder) + L"\\Prelude Player\\data\\barra-de-tarefas.txt";
}

void readFile(Music& music, std::wstring const& path) {
    HANDLE file = CreateFileW(path.c_str(), GENERIC_READ, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                              nullptr, OPEN_EXISTING, 0, nullptr);
    if (file == INVALID_HANDLE_VALUE) return;
    char text[256] = {};
    DWORD got = 0;
    BOOL ok = ReadFile(file, text, sizeof(text) - 1, &got, nullptr);
    CloseHandle(file);
    if (!ok) return;
    int show = 1;
    unsigned c[4];
    if (sscanf(text, "mostrar=%d tons=%6x,%6x,%6x,%6x", &show, &c[0], &c[1], &c[2], &c[3]) == 5) {
        music.show = show != 0;
        for (int i = 0; i < 4; i++) music.tones[i] = RGB((c[i] >> 16) & 255, (c[i] >> 8) & 255, c[i] & 255);
    }
}

void readLoop() {
    winrt::init_apartment(winrt::apartment_type::multi_threaded);
    media::GlobalSystemMediaTransportControlsSessionManager manager{nullptr};
    std::wstring known;  // música cuja capa já foi lida
    int coverTries = 0;
    std::wstring const file = filePath();
    while (!g_stop) {
        Music now;
        {
            std::lock_guard guard(g_lock);
            now = g_music;
        }
        bool open = false;
        try {
            if (!manager) {
                manager = finish(media::GlobalSystemMediaTransportControlsSessionManager::RequestAsync());
            }
            media::GlobalSystemMediaTransportControlsSession session{nullptr};
            media::GlobalSystemMediaTransportControlsSession other{nullptr}, paused{nullptr};
            for (auto const& each : manager.GetSessions()) {
                std::wstring id(each.SourceAppUserModelId());
                if (isPrelude(id)) {
                    session = each;
                } else if (isPlaying(each)) {
                    // Com dois tocando, continua no que já estava na barra.
                    if (!other || id == now.source) other = each;
                } else if (id == now.source) {
                    paused = each;
                }
            }
            Others others;
            {
                std::lock_guard guard(g_lock);
                others = g_options.others;
            }
            bool mine = session && isPlaying(session);
            now.away = others == Others::hide && other && !mine;
            // Quem está tocando tem a vez. O outro app pausado só fica se o Prelude estiver fechado:
            // assim ainda dá para continuar o vídeo pela barra.
            if (others == Others::show && !mine) {
                if (other) session = other;
                else if (!session) session = paused;
            }
            if (session) {
                std::wstring source(session.SourceAppUserModelId());
                if (isPrelude(source)) source.clear();
                if (source != now.source) {
                    now.source = source;
                    now.changed = Clock::now();
                    known = L"\n";  // o mesmo título em outro app tem outra capa
                    std::lock_guard guard(g_lock);
                    g_orders.clear();  // o clique era para o app anterior
                }
                std::vector<Order> orders;
                {
                    std::lock_guard guard(g_lock);
                    orders.swap(g_orders);
                }
                for (Order order : orders) {
                    if (order == Order::toggle) finish(session.TryTogglePlayPauseAsync());
                    if (order == Order::next) finish(session.TrySkipNextAsync());
                    if (order == Order::prev) finish(session.TrySkipPreviousAsync());
                }
                auto info = session.GetPlaybackInfo();
                bool playing =
                    info.PlaybackStatus() == media::GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
                if (playing != now.playing || !now.open) now.changed = Clock::now();
                now.playing = playing;
                now.rate = info.PlaybackRate() ? info.PlaybackRate().Value() : 1.0;
                auto line = session.GetTimelineProperties();
                auto seconds = [](auto span) { return std::chrono::duration<double>(span).count(); };
                now.position = seconds(line.Position());
                now.length = seconds(line.EndTime());
                if (playing) {
                    double late = seconds(winrt::clock::now() - line.LastUpdatedTime());
                    if (late > 0 && late < 24 * 3600) now.position += late * now.rate;
                }
                now.at = Clock::now();
                auto track = finish(session.TryGetMediaPropertiesAsync());
                now.title = track.Title();
                now.artist = track.Artist();
                std::wstring key = now.title + L"\n" + now.artist + L"\n" + std::wstring(track.AlbumTitle());
                if (key != known) {
                    known = key;
                    coverTries = 3;  // a capa às vezes chega um pouco depois do título
                    now.cover.clear();
                    now.coverId++;
                }
                if (coverTries > 0) {
                    coverTries--;
                    auto bytes = readCover(track.Thumbnail());
                    if (!bytes.empty() && bytes != now.cover) {
                        now.cover = std::move(bytes);
                        now.coverId++;
                    }
                }
                open = true;
            }
        } catch (winrt::hresult_error const& e) {
            Wh_Log(L"midia: %08X", static_cast<unsigned>(e.code()));
            manager = nullptr;
        } catch (...) {
            manager = nullptr;
        }
        now.open = open;
        readFile(now, file);
        // O Prelude só grava as cores das capas dele.
        if (!now.source.empty()) std::copy(std::begin(BRAND), std::end(BRAND), now.tones);
        std::unique_lock guard(g_lock);
        g_music = std::move(now);
        if (!open) g_orders.clear();
        guard.unlock();
        refresh();
        guard.lock();
        g_wake.wait_for(guard, open ? 500ms : 2000ms, [] { return g_stop || !g_orders.empty(); });
    }
    manager = nullptr;
    winrt::uninit_apartment();
}

// ---------- Desenho ----------

using namespace Gdiplus;

float smooth(float a, float b, float x) {
    float t = std::clamp((x - a) / (b - a), 0.f, 1.f);
    return t * t * (3 - 2 * t);
}

/// As mesmas quatro ondas do Prelude: nascem à esquerda e crescem com a música.
void wave(GraphicsPath& path, RectF box, float p, float seconds, float amp, int layer) {
    static constexpr float SHAPE[4][6] = {{118, 40, 1.12f, 0.0f, 0.00f, 0.06f},
                                          {164, 29, 1.38f, 1.9f, 0.06f, 0.28f},
                                          {92, 52, 1.00f, 3.7f, 0.26f, 0.52f},
                                          {138, 21, 1.26f, 5.1f, 0.48f, 0.78f}};
    auto [length, speed, force, start, from, to] = SHAPE[layer];
    float w = box.Width, line = box.Height * 0.76f, end = std::max(1.f, p * w);
    float wide = std::clamp(w / 320, 0.8f, 1.5f);
    float k = 6.2831853f / (length * wide), phase = k * speed * wide * seconds - start;
    float high = std::min(line - 1, (line - 1.5f) * amp * force * smooth(from, to, p) * (0.72f + 0.28f * p) *
                                        (0.8f + 0.2f * std::sin(seconds * 0.9f + start * 2)));
    constexpr int N = 48;
    PointF points[N + 3];
    float soft = std::max(1.f, end * 0.35f);
    for (int i = 0; i <= N; i++) {
        float x = end * i / N;
        float hill = 0.5f + 0.5f * std::sin(k * x - phase);
        float edge = smooth(0, std::min(70.f, soft), x) * smooth(0, std::min(60.f, soft), end - x);
        points[i] = PointF(box.X + x, box.Y + line - hill * hill * high * (0.5f + 0.5f * x / end) * edge);
    }
    points[N + 1] = PointF(box.X + end, box.Y + line);
    points[N + 2] = PointF(box.X, box.Y + line);
    path.AddPolygon(points, N + 3);
}

void rounded(GraphicsPath& path, RectF r, float radius) {
    float d = radius * 2;
    path.AddArc(r.X, r.Y, d, d, 180, 90);
    path.AddArc(r.GetRight() - d, r.Y, d, d, 270, 90);
    path.AddArc(r.GetRight() - d, r.GetBottom() - d, d, d, 0, 90);
    path.AddArc(r.X, r.GetBottom() - d, d, d, 90, 90);
    path.CloseFigure();
}

enum Zone { outside = -1, app, prev, toggle, next, zones };

struct Layout {
    RectF part[zones];
    RectF waves;
    bool hasWaves;
};

constexpr int COMPACT = 138;

/// Em pixels de tela 100%; `width` e `height` já divididos pela escala.
Layout arrange(float width, float height, Options const& o) {
    Layout l{};
    if (o.compact) {
        // A capa ocupa o começo; sob os botões, um fio com o andamento.
        float button = 31, top = o.waves ? 1.f : (height - 32) / 2;
        l.part[app] = RectF(0, 4, 40, height - 8);
        for (int i = 0; i < 3; i++) l.part[prev + i] = RectF(43 + button * i, top + (o.waves ? 2 : 0), button - 2, o.waves ? height - 18 : 32);
        l.waves = RectF(46, height - 17, 3 * button - 8, 14);
        l.hasWaves = o.waves;
        return l;
    }
    bool waves = o.waves;
    float button = 34, y = (height - button) / 2;
    float waveWidth = waves && width >= 330 ? std::clamp(width * 0.34f, 90.f, 220.f) : 0;
    float text = width - 3 * button - (waveWidth > 0 ? waveWidth + 14 : 6);
    l.part[app] = RectF(0, 4, text, height - 8);
    for (int i = 0; i < 3; i++) l.part[prev + i] = RectF(text + 2 + button * i, y, button - 2, button);
    l.waves = RectF(text + 3 * button + 8, height / 2 - 14, waveWidth, 24);
    l.hasWaves = waveWidth > 0;
    return l;
}

void symbol(Graphics& g, Brush const& ink, RectF r, Zone zone, bool playing) {
    float x = r.X + r.Width / 2, y = r.Y + r.Height / 2, s = 6;
    auto arrow = [&](float from, float to) {
        PointF p[3] = {{from, y - s}, {from, y + s}, {to, y}};
        g.FillPolygon(&ink, p, 3);
    };
    if (zone == toggle && playing) {
        g.FillRectangle(&ink, x - 5, y - s, 3.6f, 2 * s);
        g.FillRectangle(&ink, x + 1.4f, y - s, 3.6f, 2 * s);
    } else if (zone == toggle) {
        arrow(x - 4, x + 7);
    } else if (zone == next) {
        arrow(x - 6, x + 3);
        g.FillRectangle(&ink, x + 4, y - s, 2.2f, 2 * s);
    } else {
        arrow(x + 6, x - 3);
        g.FillRectangle(&ink, x - 6.2f, y - s, 2.2f, 2 * s);
    }
}

bool lightTaskbar() {
    DWORD value = 0, size = sizeof(value);
    return RegGetValueW(HKEY_CURRENT_USER, L"Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
                        L"SystemUsesLightTheme", RRF_RT_REG_DWORD, nullptr, &value, &size) == ERROR_SUCCESS &&
           value == 1;
}

struct Scene {
    Music music;
    Options options;
    std::unique_ptr<Bitmap> cover;
    unsigned coverId = ~0u;
    float phase = 8, amp = 0.12f;
    bool light = false, still = false;
    Clock::time_point last = Clock::now();

    float progress() const {
        double at = music.position;
        if (music.playing) at += std::chrono::duration<double>(Clock::now() - music.at).count() * music.rate;
        return music.length > 0 ? static_cast<float>(std::clamp(at / music.length, 0.0, 1.0)) : 0.f;
    }

    void update() {
        {
            std::lock_guard guard(g_lock);
            music = g_music;
            options = g_options;
        }
        if (coverId != music.coverId) {
            coverId = music.coverId;
            cover.reset();
            if (!music.cover.empty()) {
                IStream* stream = SHCreateMemStream(music.cover.data(), static_cast<UINT>(music.cover.size()));
                if (stream) {
                    Bitmap full(stream);
                    if (full.GetLastStatus() == Ok && full.GetWidth() > 0 && full.GetHeight() > 0) {
                        // Guarda só a miniatura, já recortada em quadrado
                        auto thumb = std::make_unique<Bitmap>(96, 96, PixelFormat32bppPARGB);
                        Graphics g(thumb.get());
                        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
                        g.SetPixelOffsetMode(PixelOffsetModeHighQuality);
                        int side = std::min(full.GetWidth(), full.GetHeight());
                        g.DrawImage(&full, Rect(0, 0, 96, 96), (full.GetWidth() - side) / 2,
                                    (full.GetHeight() - side) / 2, side, side, UnitPixel);
                        cover = std::move(thumb);
                    }
                    stream->Release();
                }
            }
        }
        light = lightTaskbar();
        BOOL animations = TRUE;
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &animations, 0);
        still = !animations;
    }

    void advance() {
        float dt = std::min(0.2f, std::chrono::duration<float>(Clock::now() - last).count());
        last = Clock::now();
        if (music.playing && !still) phase += dt;
        float target = music.playing ? 1.f : 0.12f;
        amp = still ? target : amp + (target - amp) * (1 - std::exp(-5 * dt));
    }

    bool moving() const { return !still && (music.playing || amp > 0.13f); }

    bool wanted() const {
        if (!music.open || !music.show || music.away || music.title.empty()) return false;
        return music.playing || !options.hide || Clock::now() - music.changed < 5min;
    }

    /// Muda quando a parte parada precisa ser refeita.
    std::wstring look(Zone hover, Zone pressed) const {
        int parts[] = {hover, pressed, music.playing, light, options.waves, options.compact, static_cast<int>(coverId),
                       static_cast<int>(music.tones[0]), static_cast<int>(music.tones[1])};
        std::wstring text = music.title + L"\n" + music.artist;
        for (int part : parts) text += L"|" + std::to_wstring(part);
        return text;
    }

    void paint(Graphics& g, float width, float height, Zone hover, Zone pressed) const {
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        g.SetTextRenderingHint(TextRenderingHintAntiAliasGridFit);
        g.SetInterpolationMode(InterpolationModeHighQualityBicubic);
        BYTE tone = light ? 0 : 255;
        auto ink = [&](BYTE alpha) { return Color(alpha, tone, tone, tone); };
        Layout l = arrange(width, height, options);
        // Quase invisível, mas suficiente para o clique não passar para a barra
        SolidBrush glass(ink(1));
        g.FillRectangle(&glass, 0.f, 0.f, width, height);
        if (hover != outside) {
            GraphicsPath path;
            rounded(path, l.part[hover], 5);
            SolidBrush brush(ink(hover == pressed ? 18 : 28));
            g.FillPath(&brush, &path);
        }
        RectF art(4, (height - 32) / 2, 32, 32);
        GraphicsPath frame;
        rounded(frame, art, 5);
        if (cover) {
            TextureBrush brush(cover.get(), WrapModeClamp);
            brush.ScaleTransform(32 / 96.f, 32 / 96.f, MatrixOrderAppend);
            brush.TranslateTransform(art.X, art.Y, MatrixOrderAppend);
            g.FillPath(&brush, &frame);
        } else {
            auto c = [&](int i) { return Color(255, GetRValue(music.tones[i]), GetGValue(music.tones[i]), GetBValue(music.tones[i])); };
            LinearGradientBrush brush(art, c(0), c(1), LinearGradientModeForwardDiagonal);
            g.FillPath(&brush, &frame);
        }
        for (Zone zone : {prev, toggle, next}) symbol(g, SolidBrush(ink(235)), l.part[zone], zone, music.playing);
        if (options.compact) return;
        FontFamily modern(L"Segoe UI Variable Text"), classic(L"Segoe UI");
        FontFamily const* family = modern.IsAvailable() ? &modern : &classic;
        Font bold(family, 12, FontStyleBold, UnitPixel), plain(family, 11, FontStyleRegular, UnitPixel);
        StringFormat format(StringFormatFlagsNoWrap);
        format.SetTrimming(StringTrimmingEllipsisCharacter);
        SolidBrush strong(ink(235)), weak(ink(165));
        float x = 44, room = l.part[app].GetRight() - x - 4, middle = height / 2;
        if (music.artist.empty()) {
            g.DrawString(music.title.c_str(), -1, &bold, RectF(x, middle - 8, room, 17), &format, &strong);
        } else {
            g.DrawString(music.title.c_str(), -1, &bold, RectF(x, middle - 16, room, 17), &format, &strong);
            g.DrawString(music.artist.c_str(), -1, &plain, RectF(x, middle, room, 16), &format, &weak);
        }
    }

    /// Só isto muda a cada quadro.
    void paintWaves(Graphics& g, float width, float height) const {
        Layout l = arrange(width, height, options);
        if (!l.hasWaves) return;
        g.SetSmoothingMode(SmoothingModeAntiAlias);
        BYTE tone = light ? 0 : 255;
        float p = progress(), y = l.waves.Y + l.waves.Height * 0.76f;
        Pen rail(Color(60, tone, tone, tone), 2);
        rail.SetLineCap(LineCapRound, LineCapRound, DashCapFlat);
        g.DrawLine(&rail, l.waves.X + p * l.waves.Width, y, l.waves.GetRight(), y);
        static constexpr BYTE STRENGTH[4] = {225, 170, 150, 130};
        for (int i = 3; i >= 0; i--) {
            GraphicsPath path;
            wave(path, l.waves, p, phase, amp, i);
            COLORREF c = music.tones[i];
            SolidBrush brush(Color(STRENGTH[i], GetRValue(c), GetGValue(c), GetBValue(c)));
            g.FillPath(&brush, &path);
        }
        if (p > 0) {
            COLORREF c = music.tones[0];
            Pen done(Color(255, GetRValue(c), GetGValue(c), GetBValue(c)), 3);
            done.SetLineCap(LineCapRound, LineCapRound, DashCapFlat);
            g.DrawLine(&done, l.waves.X, y, l.waves.X + std::max(1.f, p * l.waves.Width), y);
        }
    }
};

// ---------- Janelas sobre a barra de tarefas (na thread do desenho) ----------

struct Strip {
    HWND bar = nullptr;     // a barra de tarefas; nunca é alterada, só medida
    HWND window = nullptr;  // a nossa janela, por cima
    RECT place{};
    float scale = 1;
    bool shown = false;
    Zone hover = outside, pressed = outside;
    std::unique_ptr<Bitmap> base;  // tudo menos as ondas
    std::wstring look;             // o que está desenhado em `base`
    float reached = -1;            // andamento do último desenho
};

Scene* g_scene = nullptr;
std::vector<std::unique_ptr<Strip>> g_strips;
constexpr wchar_t CLASS_NAME[] = L"PreludeBarraDeTarefas";
constexpr UINT_PTR CHECK = 1, FRAME = 2;

HINSTANCE self() {
    HMODULE module = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
                       reinterpret_cast<LPCWSTR>(&self), &module);
    return module;
}

void draw(Strip& strip) {
    int w = strip.place.right - strip.place.left, h = strip.place.bottom - strip.place.top;
    if (w <= 0 || h <= 0) return;
    BITMAPINFO info{};
    info.bmiHeader = {sizeof(BITMAPINFOHEADER), w, -h, 1, 32, BI_RGB};
    void* bits = nullptr;
    HDC dc = CreateCompatibleDC(nullptr);
    HBITMAP bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &bits, nullptr, 0);
    if (dc && bitmap) {
        HGDIOBJ old = SelectObject(dc, bitmap);
        {
            float width = w / strip.scale, height = h / strip.scale;
            std::wstring look = g_scene->look(strip.hover, strip.pressed) + std::to_wstring(w) + L"x" + std::to_wstring(h);
            if (!strip.base || look != strip.look) {
                strip.look = look;
                strip.base = std::make_unique<Bitmap>(w, h, PixelFormat32bppPARGB);
                Graphics g(strip.base.get());
                g.ScaleTransform(strip.scale, strip.scale);
                g_scene->paint(g, width, height, strip.hover, strip.pressed);
            }
            Bitmap canvas(w, h, w * 4, PixelFormat32bppPARGB, static_cast<BYTE*>(bits));
            Graphics g(&canvas);
            g.SetCompositingMode(CompositingModeSourceCopy);
            g.DrawImage(strip.base.get(), 0, 0, w, h);
            g.SetCompositingMode(CompositingModeSourceOver);
            g.ScaleTransform(strip.scale, strip.scale);
            g_scene->paintWaves(g, width, height);
        }
        POINT at{strip.place.left, strip.place.top}, zero{};
        SIZE size{w, h};
        BLENDFUNCTION blend{AC_SRC_OVER, 0, 255, AC_SRC_ALPHA};
        UpdateLayeredWindow(strip.window, nullptr, &at, &size, dc, &zero, 0, &blend, ULW_ALPHA);
        SelectObject(dc, old);
    }
    if (bitmap) DeleteObject(bitmap);
    if (dc) DeleteDC(dc);
}

/// O nome com que a janela se apresenta ao Windows, se ela disser um.
std::wstring windowId(HWND window) {
    static constexpr PROPERTYKEY ID = {{0x9F4C2855, 0x9F79, 0x4B39, {0xA8, 0xD0, 0xE1, 0xD4, 0x2D, 0xE1, 0xD5, 0xF3}}, 5};
    std::wstring id;
    IPropertyStore* store = nullptr;
    if (FAILED(SHGetPropertyStoreForWindow(window, IID_PPV_ARGS(&store)))) return id;
    PROPVARIANT value;
    PropVariantInit(&value);
    if (SUCCEEDED(store->GetValue(ID, &value)) && value.vt == VT_LPWSTR && value.pwszVal) id = value.pwszVal;
    PropVariantClear(&value);
    store->Release();
    return id;
}

struct Wanted {
    std::wstring source;  // vazio = Prelude
    HWND window;
};

BOOL CALLBACK findApp(HWND window, LPARAM out) {
    auto& wanted = *reinterpret_cast<Wanted*>(out);
    if (!IsWindowVisible(window) || GetWindow(window, GW_OWNER)) return TRUE;
    DWORD id = 0;
    GetWindowThreadProcessId(window, &id);
    HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, id);
    if (!process) return TRUE;
    wchar_t path[MAX_PATH];
    DWORD size = MAX_PATH;
    BOOL ok = QueryFullProcessImageNameW(process, 0, path, &size);
    CloseHandle(process);
    if (!ok) return TRUE;
    PCWSTR file = PathFindFileNameW(path);
    std::wstring stem(file, static_cast<PCWSTR>(PathFindExtensionW(file)));
    PCWSTR source = wanted.source.empty() ? L"prelude-player.exe" : wanted.source.c_str();
    // Apps comuns se apresentam pelo nome do arquivo ("vlc.exe", "Chrome"); os da loja, por um código.
    if (_wcsicmp(file, source) && _wcsicmp(stem.c_str(), source) &&
        (wanted.source.empty() || _wcsicmp(windowId(window).c_str(), source))) {
        return TRUE;
    }
    wanted.window = window;
    return FALSE;
}

void act(Zone zone) {
    if (zone == app) {
        Wanted wanted{g_scene->music.source, nullptr};
        EnumWindows(findApp, reinterpret_cast<LPARAM>(&wanted));
        HWND window = wanted.window;
        if (window) {
            if (IsIconic(window)) ShowWindowAsync(window, SW_RESTORE);
            SetForegroundWindow(window);
        }
        return;
    }
    Order order = zone == prev ? Order::prev : zone == next ? Order::next : Order::toggle;
    {
        std::lock_guard guard(g_lock);
        if (g_orders.size() < 8) g_orders.push_back(order);
    }
    g_wake.notify_all();
}

Zone zoneAt(Strip const& strip, LPARAM point) {
    float x = static_cast<short>(LOWORD(point)) / strip.scale, y = static_cast<short>(HIWORD(point)) / strip.scale;
    Layout l = arrange((strip.place.right - strip.place.left) / strip.scale,
                       (strip.place.bottom - strip.place.top) / strip.scale, g_scene->options);
    for (int i = 0; i < zones; i++) {
        if (l.part[i].Contains(x, y)) return static_cast<Zone>(i);
    }
    return outside;
}

LRESULT CALLBACK windowProc(HWND window, UINT message, WPARAM w, LPARAM l) {
    auto* strip = reinterpret_cast<Strip*>(GetWindowLongPtrW(window, GWLP_USERDATA));
    if (!strip || !g_scene) return DefWindowProcW(window, message, w, l);
    switch (message) {
        case WM_MOUSEACTIVATE:
            return MA_NOACTIVATE;
        case WM_MOUSEMOVE: {
            Zone zone = zoneAt(*strip, l);
            if (zone != strip->hover) {
                strip->hover = zone;
                draw(*strip);
            }
            TRACKMOUSEEVENT track{sizeof(track), TME_LEAVE, window, 0};
            TrackMouseEvent(&track);
            return 0;
        }
        case WM_MOUSELEAVE:
            strip->hover = strip->pressed = outside;
            draw(*strip);
            return 0;
        case WM_LBUTTONDOWN:
            strip->pressed = zoneAt(*strip, l);
            draw(*strip);
            return 0;
        case WM_LBUTTONUP: {
            Zone zone = zoneAt(*strip, l);
            bool same = zone == strip->pressed && zone != outside;
            strip->pressed = outside;
            draw(*strip);
            if (same) act(zone);
            return 0;
        }
    }
    return DefWindowProcW(window, message, w, l);
}

/// Janelas do próprio Windows que ocupam a tela sem ser um app em tela cheia.
bool shellWindow(HWND window) {
    static constexpr PCWSTR NAMES[] = {L"Progman", L"WorkerW", L"Shell_TrayWnd", L"Shell_SecondaryTrayWnd",
                                       L"XamlExplorerHostIslandWindow", L"ForegroundStaging",
                                       L"MultitaskingViewFrame", CLASS_NAME};
    wchar_t name[64] = {};
    GetClassNameW(window, name, 64);
    return std::any_of(std::begin(NAMES), std::end(NAMES), [&](PCWSTR each) { return !wcscmp(name, each); });
}

bool fillsScreen(HWND window, MONITORINFO const& info) {
    RECT r;
    RECT const& all = info.rcMonitor;
    if (!GetWindowRect(window, &r)) return false;
    if (r.left > all.left || r.top > all.top || r.right < all.right || r.bottom < all.bottom) return false;
    // Muitos players continuam "maximizados" em tela cheia. Uma janela só maximizada para na
    // barra de tarefas; se a barra é recolhível, também cobre tudo, mas tem barra de título.
    return !IsZoomed(window) || !EqualRect(&info.rcWork, &all) ||
           (GetWindowLongPtrW(window, GWL_STYLE) & WS_CAPTION) != WS_CAPTION;
}

struct Search {
    HMONITOR monitor;
    MONITORINFO info;
    HWND front;
    DWORD working;  // app em uso neste monitor, numa janela comum; 0 = nenhum
    bool found;
};

/// Das janelas de cima para as de baixo: a primeira que ocupa a tela decide.
BOOL CALLBACK findFull(HWND window, LPARAM out) {
    auto& search = *reinterpret_cast<Search*>(out);
    if (!IsWindowVisible(window) || IsIconic(window) || shellWindow(window)) return TRUE;
    LONG_PTR extra = GetWindowLongPtrW(window, GWL_EXSTYLE);
    // Camadas que deixam o clique passar (contadores de FPS, gravadores) não são um vídeo.
    if (extra & (WS_EX_TRANSPARENT | WS_EX_NOACTIVATE)) return TRUE;
    if (MonitorFromWindow(window, MONITOR_DEFAULTTONULL) != search.monitor) return TRUE;
    // Apps em segundo plano e de outra área de trabalho continuam "visíveis", mas escondidos.
    DWORD cloaked = 0;
    if (SUCCEEDED(DwmGetWindowAttribute(window, DWMWA_CLOAKED, &cloaked, sizeof(cloaked))) && cloaked) return TRUE;
    DWORD process = 0;
    GetWindowThreadProcessId(window, &process);
    if (fillsScreen(window, search.info)) {
        // Outro app em uso por cima traz a barra de tarefas de volta; os controles do próprio player, não.
        search.found = !search.working || search.working == process;
        return FALSE;
    }
    if (window == search.front) search.working = process;
    // Uma janela maximizada por cima esconde o que estiver embaixo.
    return !IsZoomed(window);
}

/// Vídeo, jogo ou apresentação em tela cheia: nada por cima. Vale também quando o vídeo está
/// em um monitor e a pessoa mexe no outro.
bool covered(HMONITOR monitor) {
    Search search{monitor, {}, GetForegroundWindow(), 0, false};
    search.info.cbSize = sizeof(search.info);
    if (!GetMonitorInfoW(monitor, &search.info)) return false;
    EnumWindows(findFull, reinterpret_cast<LPARAM>(&search));
    return search.found;
}

/// Onde desenhar nesta barra; `false` se não couber ou se ela estiver escondida.
bool place(Strip& strip) {
    RECT bar;
    if (!IsWindowVisible(strip.bar) || !GetWindowRect(strip.bar, &bar)) return false;
    HMONITOR monitor = MonitorFromRect(&bar, MONITOR_DEFAULTTONEAREST);
    MONITORINFO info{};
    info.cbSize = sizeof(info);
    if (!GetMonitorInfoW(monitor, &info)) return false;
    RECT seen;
    IntersectRect(&seen, &bar, &info.rcMonitor);
    int height = bar.bottom - bar.top, width = bar.right - bar.left;
    if (height <= 0 || width < height * 4) return false;                    // barra em pé
    if ((seen.bottom - seen.top) * 3 < height * 2 ) return false;  // recolhida
    if (g_scene->options.fullscreen && covered(monitor)) return false;

    Options const& o = g_scene->options;
    float scale = GetDpiForWindow(strip.bar) / 96.f;
    if (scale <= 0) scale = 1;
    int wanted = static_cast<int>((o.compact ? COMPACT : std::clamp(o.width, 200, 700)) * scale), gap = static_cast<int>(o.gap * scale);
    int left = bar.left + gap;
    if (o.right) {
        int limit = bar.right - static_cast<int>(120 * scale);
        RECT tray;
        HWND clock = FindWindowExW(strip.bar, nullptr, L"TrayNotifyWnd", nullptr);
        if (clock && GetWindowRect(clock, &tray) && tray.left > bar.left + width / 2 && tray.left < bar.right) {
            limit = tray.left;
        }
        left = limit - gap - wanted;
    }
    if (left < bar.left || left + wanted > bar.right) return false;
    strip.place = {left, bar.top, left + wanted, bar.bottom};
    strip.scale = scale;
    return true;
}

bool above(HWND window, HWND other) {
    for (HWND w = GetWindow(other, GW_HWNDPREV); w; w = GetWindow(w, GW_HWNDPREV)) {
        if (w == window) return true;
    }
    return false;
}

BOOL CALLBACK collect(HWND window, LPARAM out) {
    wchar_t name[32] = {};
    GetClassNameW(window, name, 32);
    if (!wcscmp(name, L"Shell_SecondaryTrayWnd")) reinterpret_cast<std::vector<HWND>*>(out)->push_back(window);
    return TRUE;
}

void check(HWND timer) {
    g_scene->update();
    // O Explorer pode reiniciar e os monitores mudar: refaz a lista sempre.
    std::vector<HWND> bars;
    if (HWND main = FindWindowW(L"Shell_TrayWnd", nullptr)) bars.push_back(main);
    if (g_scene->options.every) EnumWindows(collect, reinterpret_cast<LPARAM>(&bars));
    std::erase_if(g_strips, [&](auto& strip) {
        if (std::find(bars.begin(), bars.end(), strip->bar) != bars.end()) return false;
        DestroyWindow(strip->window);
        return true;
    });
    for (HWND bar : bars) {
        if (std::any_of(g_strips.begin(), g_strips.end(), [&](auto& s) { return s->bar == bar; })) continue;
        auto strip = std::make_unique<Strip>();
        strip->bar = bar;
        strip->window = CreateWindowExW(WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, CLASS_NAME,
                                        L"Prelude", WS_POPUP, 0, 0, 1, 1, nullptr, nullptr, self(), nullptr);
        if (!strip->window) continue;
        SetWindowLongPtrW(strip->window, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(strip.get()));
        g_strips.push_back(std::move(strip));
    }
    bool wanted = g_scene->wanted(), any = false;
    g_scene->advance();
    for (auto& strip : g_strips) {
        RECT before = strip->place;
        bool show = wanted && place(*strip);
        if (show) {
            float reached = g_scene->progress();
            // Parado e igual ao que já está na tela: não há o que fazer
            if (!strip->shown || !EqualRect(&before, &strip->place) || std::abs(reached - strip->reached) > 0.002f ||
                strip->look.rfind(g_scene->look(strip->hover, strip->pressed), 0) != 0 || g_scene->moving()) {
                strip->reached = reached;
                draw(*strip);
            }
            // Um clique na barra a traz para a frente: volta para cima dela.
            if (!strip->shown || !above(strip->window, strip->bar)) {
                SetWindowPos(strip->window, HWND_TOPMOST, 0, 0, 0, 0,
                             SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
            }
        } else if (strip->shown) {
            ShowWindow(strip->window, SW_HIDE);
        }
        strip->shown = show;
        any |= show;
    }
    if (any && g_scene->options.waves && g_scene->moving()) {
        SetTimer(timer, FRAME, 66, nullptr);
    } else {
        KillTimer(timer, FRAME);
    }
}

void paintLoop() {
    SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    GdiplusStartupInput input;
    ULONG_PTR token = 0;
    if (GdiplusStartup(&token, &input, nullptr) != Ok) return;
    WNDCLASSW kind{};
    kind.lpfnWndProc = windowProc;
    kind.hInstance = self();
    kind.lpszClassName = CLASS_NAME;
    kind.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    RegisterClassW(&kind);
    {
        Scene scene;
        g_scene = &scene;
        // Só recebe os relógios; nunca aparece.
        HWND timer = CreateWindowExW(0, CLASS_NAME, L"", 0, 0, 0, 0, 0, HWND_MESSAGE, nullptr, self(), nullptr);
        MSG message;
        PeekMessageW(&message, nullptr, 0, 0, PM_NOREMOVE);  // cria a fila antes de anunciar a thread
        g_painterId = GetCurrentThreadId();
        SetTimer(timer, CHECK, 300, nullptr);
        while (!g_stop && GetMessageW(&message, nullptr, 0, 0) > 0) {
            if (message.message == WM_REFRESH || (message.message == WM_TIMER && message.wParam == CHECK)) {
                check(timer);
            } else if (message.message == WM_TIMER && message.wParam == FRAME) {
                scene.advance();
                for (auto& strip : g_strips) {
                    if (strip->shown) draw(*strip);
                }
            } else {
                DispatchMessageW(&message);
            }
        }
        g_painterId = 0;
        for (auto& strip : g_strips) DestroyWindow(strip->window);
        g_strips.clear();
        DestroyWindow(timer);
        g_scene = nullptr;
    }
    UnregisterClassW(CLASS_NAME, self());
    GdiplusShutdown(token);
}

/// Nenhuma falha pode escapar de uma thread: isso fecharia o processo.
void guarded(void (*work)()) {
    try {
        work();
    } catch (...) {
        Wh_Log(L"parou por um erro");
    }
}

void loadOptions() {
    Options o;
    PCWSTR style = Wh_GetStringSetting(L"estilo");
    o.compact = style && wcscmp(style, L"compacto") == 0;
    if (style) Wh_FreeStringSetting(style);
    PCWSTR side = Wh_GetStringSetting(L"lado");
    o.right = !side || wcscmp(side, L"esquerda") != 0;
    if (side) Wh_FreeStringSetting(side);
    o.gap = std::clamp(Wh_GetIntSetting(L"distancia"), 0, 2000);
    o.width = std::clamp(Wh_GetIntSetting(L"largura"), 200, 700);
    o.waves = Wh_GetIntSetting(L"ondas") != 0;
    o.hide = Wh_GetIntSetting(L"esconder") != 0;
    o.every = Wh_GetIntSetting(L"monitores") != 0;
    o.fullscreen = Wh_GetIntSetting(L"telacheia") != 0;
    PCWSTR others = Wh_GetStringSetting(L"outros");
    if (others && !wcscmp(others, L"esconder")) o.others = Others::hide;
    if (others && !wcscmp(others, L"mostrar")) o.others = Others::show;
    if (others) Wh_FreeStringSetting(others);
    std::lock_guard guard(g_lock);
    g_options = o;
}

}  // namespace

BOOL WhTool_ModInit() {
    loadOptions();
    g_stop = false;
    g_reader = std::thread(guarded, readLoop);
    g_painter = std::thread(guarded, paintLoop);
    return TRUE;
}

void WhTool_ModSettingsChanged() {
    loadOptions();
    refresh();
}

void WhTool_ModUninit() {
    {
        std::lock_guard guard(g_lock);
        g_stop = true;
    }
    g_wake.notify_all();
    if (DWORD id = g_painterId) PostThreadMessageW(id, WM_QUIT, 0, 0);
    if (g_painter.joinable()) g_painter.join();
    if (g_reader.joinable()) g_reader.join();
}

// ---------- Processo separado ----------
// O Windhawk carrega este mod dentro do próprio windhawk.exe, que só abre outra
// cópia dele marcada para este mod. É nela que tudo acima acontece. O caminho é o
// da página "Mods as tools" da documentação oficial.

namespace {
bool g_launcher = false;

enum class Role { none, launcher, tool };

Role role() {
    DWORD session = 0;
    if (!ProcessIdToSessionId(GetCurrentProcessId(), &session) || session == 0) return Role::none;
    int count = 0;
    LPWSTR* words = CommandLineToArgvW(GetCommandLineW(), &count);
    if (!words) return Role::none;
    Role result = Role::launcher;
    for (int i = 1; i < count; i++) {
        if (!wcscmp(words[i], L"-service") || !wcscmp(words[i], L"-service-start") ||
            !wcscmp(words[i], L"-service-stop")) {
            result = Role::none;
            break;
        }
        if (!wcscmp(words[i], L"-tool-mod")) {
            result = i + 1 < count && !wcscmp(words[i + 1], WH_MOD_ID) ? Role::tool : Role::none;
            break;
        }
    }
    LocalFree(words);
    return result;
}

/// No processo da ferramenta, o programa original não chega a começar.
void WINAPI skipProgram() {
    ExitThread(0);
}
}  // namespace

BOOL Wh_ModInit() {
    switch (role()) {
        case Role::none:
            return FALSE;
        case Role::launcher:
            g_launcher = true;
            return TRUE;
        case Role::tool:
            break;
    }
    // Uma cópia só. Fica aberto até o processo acabar.
    HANDLE only = CreateMutexW(nullptr, TRUE, L"windhawk-tool-mod_" WH_MOD_ID);
    if (!only || GetLastError() == ERROR_ALREADY_EXISTS) ExitProcess(1);
    auto* base = reinterpret_cast<BYTE*>(GetModuleHandleW(nullptr));
    auto* dos = reinterpret_cast<IMAGE_DOS_HEADER*>(base);
    auto* nt = reinterpret_cast<IMAGE_NT_HEADERS*>(base + dos->e_lfanew);
    void* start = base + nt->OptionalHeader.AddressOfEntryPoint;
    if (!Wh_SetFunctionHook(start, reinterpret_cast<void*>(skipProgram), nullptr) || !WhTool_ModInit()) ExitProcess(1);
    return TRUE;
}

void Wh_ModAfterInit() {
    if (!g_launcher) return;
    wchar_t path[MAX_PATH];
    DWORD length = GetModuleFileNameW(nullptr, path, MAX_PATH);
    if (length == 0 || length == MAX_PATH) return;
    std::wstring line = L"\"" + std::wstring(path) + L"\" -tool-mod \"" WH_MOD_ID L"\"";
    STARTUPINFOW startup{};
    startup.cb = sizeof(startup);
    startup.dwFlags = STARTF_FORCEOFFFEEDBACK;
    PROCESS_INFORMATION process{};
    if (!CreateProcessW(path, line.data(), nullptr, nullptr, FALSE, NORMAL_PRIORITY_CLASS, nullptr, nullptr, &startup,
                        &process)) {
        Wh_Log(L"nao abriu o processo: %lu", GetLastError());
        return;
    }
    CloseHandle(process.hThread);
    CloseHandle(process.hProcess);
}

void Wh_ModSettingsChanged() {
    if (!g_launcher) WhTool_ModSettingsChanged();
}

void Wh_ModUninit() {
    if (g_launcher) return;
    WhTool_ModUninit();
    ExitProcess(0);
}
