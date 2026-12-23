//! Xavier Launcher: janela SDL2, contexto OpenGL ES 2 e loop de eventos.
//!
//! O loop só desenha quando algo muda. Parado, dorme até o próximo evento ou prazo.

mod app;
mod config;
mod gfx;
mod icons;
mod luna;
mod nav;
mod system;
mod view;
mod wallpaper;

use app::{App, Input};
use gfx::{DESIGN_WIDTH, Gfx};
use nav::Dir;
use sdl::{SDL_EventType as Ev, SDL_Scancode as Key, SDL_WindowEventID as Win};
use sdl2_sys as sdl;
use std::ffi::CStr;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn sdl_error() -> String {
    unsafe { CStr::from_ptr(sdl::SDL_GetError()) }.to_string_lossy().into_owned()
}

/// Acorda o `SDL_WaitEventTimeout` a partir de outra thread.
fn wake() {
    unsafe {
        let mut event: sdl::SDL_Event = std::mem::zeroed();
        event.type_ = Ev::SDL_USEREVENT as u32;
        sdl::SDL_PushEvent(&mut event);
    }
}

struct Window {
    window: *mut sdl::SDL_Window,
}

impl Window {
    fn open() -> Result<(Self, glow::Context), String> {
        use sdl::SDL_GLattr as Attr;
        unsafe {
            // Sem isto o webOS trata "Voltar" como sair do app.
            sdl::SDL_SetHint(c"SDL_WEBOS_ACCESS_POLICY_KEYS_BACK".as_ptr(), c"true".as_ptr());
            sdl::SDL_SetHint(c"SDL_VIDEO_ALLOW_SCREENSAVER".as_ptr(), c"1".as_ptr());
            if sdl::SDL_Init(sdl::SDL_INIT_VIDEO) != 0 {
                return Err(sdl_error());
            }
            for (attr, value) in [
                (Attr::SDL_GL_CONTEXT_PROFILE_MASK, sdl::SDL_GLprofile::SDL_GL_CONTEXT_PROFILE_ES as i32),
                (Attr::SDL_GL_CONTEXT_MAJOR_VERSION, 2),
                (Attr::SDL_GL_CONTEXT_MINOR_VERSION, 0),
                (Attr::SDL_GL_RED_SIZE, 8),
                (Attr::SDL_GL_GREEN_SIZE, 8),
                (Attr::SDL_GL_BLUE_SIZE, 8),
                (Attr::SDL_GL_DEPTH_SIZE, 0),
                (Attr::SDL_GL_DOUBLEBUFFER, 1),
            ] {
                sdl::SDL_GL_SetAttribute(attr, value);
            }
            let tv = cfg!(target_arch = "arm");
            let mode = if tv {
                sdl::SDL_WindowFlags::SDL_WINDOW_FULLSCREEN_DESKTOP
            } else {
                sdl::SDL_WindowFlags::SDL_WINDOW_RESIZABLE
            };
            let window = sdl::SDL_CreateWindow(
                c"Xavier Launcher".as_ptr(),
                sdl::SDL_WINDOWPOS_UNDEFINED_MASK as i32,
                sdl::SDL_WINDOWPOS_UNDEFINED_MASK as i32,
                1920,
                1080,
                sdl::SDL_WindowFlags::SDL_WINDOW_OPENGL as u32 | mode as u32,
            );
            if window.is_null() {
                return Err(sdl_error());
            }
            if sdl::SDL_GL_CreateContext(window).is_null() {
                return Err(sdl_error());
            }
            sdl::SDL_GL_SetSwapInterval(1);
            // Texto só é capturado enquanto um campo está em edição (abre o teclado da TV).
            sdl::SDL_StopTextInput();
            let gl =
                glow::Context::from_loader_function_cstr(|name| sdl::SDL_GL_GetProcAddress(name.as_ptr()).cast_const());
            Ok((Self { window }, gl))
        }
    }

    fn drawable_size(&self) -> (i32, i32) {
        let (mut w, mut h) = (0, 0);
        unsafe { sdl::SDL_GL_GetDrawableSize(self.window, &mut w, &mut h) };
        (w, h)
    }

    /// Converte coordenadas da janela para o espaço de projeto.
    fn to_design(&self, x: i32, y: i32) -> (f32, f32) {
        let mut w = 0;
        unsafe { sdl::SDL_GetWindowSize(self.window, &mut w, std::ptr::null_mut()) };
        let k = DESIGN_WIDTH / w.max(1) as f32;
        (x as f32 * k, y as f32 * k)
    }
}

/// Teclas do controle (SDL-webOS) e equivalentes de teclado (F1 a F4 são as teclas coloridas).
fn key_input(key: &sdl::SDL_KeyboardEvent) -> Option<Input> {
    let code = key.keysym.scancode as u32;
    let input = match code {
        c if c == Key::SDL_SCANCODE_LEFT as u32 => Input::Move(Dir::Left),
        c if c == Key::SDL_SCANCODE_RIGHT as u32 => Input::Move(Dir::Right),
        c if c == Key::SDL_SCANCODE_UP as u32 => Input::Move(Dir::Up),
        c if c == Key::SDL_SCANCODE_DOWN as u32 => Input::Move(Dir::Down),
        c if c == Key::SDL_SCANCODE_BACKSPACE as u32 => Input::Erase,
        // As demais não repetem enquanto a tecla está pressionada.
        _ if key.repeat != 0 => return None,
        c if [Key::SDL_SCANCODE_RETURN, Key::SDL_SCANCODE_KP_ENTER, Key::SDL_SCANCODE_SELECT]
            .map(|k| k as u32)
            .contains(&c) =>
        {
            Input::Ok
        }
        c if c == Key::SDL_SCANCODE_ESCAPE as u32 || c == Key::SDL_SCANCODE_AC_BACK as u32 || c == 482 => Input::Back,
        c if c == 486 || c == Key::SDL_SCANCODE_F1 as u32 => Input::Red,
        c if c == 487 || c == Key::SDL_SCANCODE_F2 as u32 => Input::Green,
        c if c == 488 || c == Key::SDL_SCANCODE_F3 as u32 => Input::Yellow,
        c if c == 489 || c == Key::SDL_SCANCODE_F4 as u32 => Input::Blue,
        // Controle pelo celular: "Voltar" chega sem scancode, só com o keysym.
        _ if matches!(key.keysym.sym, 461 | 2_097_155) => Input::Back,
        _ => return None,
    };
    Some(input)
}

fn read_clock() -> view::Clock {
    const DAYS: [&str; 7] = ["Dom", "Seg", "Ter", "Qua", "Qui", "Sex", "Sáb"];
    const MONTHS: [&str; 12] = [
        "Janeiro",
        "Fevereiro",
        "Março",
        "Abril",
        "Maio",
        "Junho",
        "Julho",
        "Agosto",
        "Setembro",
        "Outubro",
        "Novembro",
        "Dezembro",
    ];
    let tm = unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut tm);
        tm
    };
    view::Clock {
        time: format!("{:02}:{:02}", tm.tm_hour, tm.tm_min),
        date: format!("{}, {} de {}", DAYS[tm.tm_wday as usize % 7], tm.tm_mday, MONTHS[tm.tm_mon as usize % 12]),
    }
}

fn until_next_minute() -> Duration {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    Duration::from_millis(60_050 - (now.as_millis() % 60_000) as u64)
}

fn run() -> Result<(), String> {
    let started = Instant::now();
    let stats = std::env::var_os("XAVIER_STATS").is_some();
    let demo = std::env::var_os("XAVIER_DEMO").is_some();

    let (window, gl) = Window::open()?;
    let (w, h) = window.drawable_size();
    let mut gfx = Gfx::new(gl, w, h)?;
    let (events, inbox) = system::Notifier::new(wake);
    let wallpapers = wallpaper::spawn(events.clone());
    let mut app = App::new(system::System::start(events, demo), wallpapers);
    app.apply_wallpaper(&gfx);
    app.refresh();

    let mut visible = true;
    let mut animating = false;
    let mut typing = false;
    let mut last_frame = Instant::now();
    let mut clock = read_clock();
    let mut first_frame = true;

    loop {
        // Espera: zero se há o que desenhar; senão, até o próximo prazo.
        let wait = if visible && (app.dirty || animating) {
            Duration::ZERO
        } else if visible {
            let deadline = app.next_deadline().map(|at| at.saturating_duration_since(Instant::now()));
            until_next_minute().min(deadline.unwrap_or(Duration::MAX))
        } else {
            // O botão Home chega como "relaunch" numa thread do SDL, que pede a janela de volta mas não
            // envia o pedido ao compositor (corrigido no SDL-webOS depois da 2.30.12-webos.8). Quem envia
            // é a próxima espera; por isso ela é curta.
            Duration::from_millis(100)
        };
        let mut event: sdl::SDL_Event = unsafe { std::mem::zeroed() };
        let mut pending = unsafe { sdl::SDL_WaitEventTimeout(&mut event, wait.as_millis() as i32) } != 0;
        while pending {
            // SAFETY: cada campo da união é lido conforme `type_`.
            let input = unsafe {
                match event.type_ {
                    t if t == Ev::SDL_QUIT as u32 => return Ok(()),
                    t if t == Ev::SDL_KEYDOWN as u32 => key_input(&event.key),
                    t if t == Ev::SDL_TEXTINPUT as u32 => {
                        let text = CStr::from_ptr(event.text.text.as_ptr()).to_string_lossy();
                        Some(Input::Text(text.into_owned()))
                    }
                    t if t == Ev::SDL_MOUSEMOTION as u32 => {
                        let (x, y) = window.to_design(event.motion.x, event.motion.y);
                        Some(Input::Pointer(x, y))
                    }
                    t if t == Ev::SDL_MOUSEBUTTONDOWN as u32 && event.button.button == 1 => {
                        let (x, y) = window.to_design(event.button.x, event.button.y);
                        Some(Input::Click(x, y))
                    }
                    t if t == Ev::SDL_MOUSEWHEEL as u32 => Some(Input::Wheel(event.wheel.y as f32)),
                    t if t == Ev::SDL_APP_DIDENTERBACKGROUND as u32 => {
                        visible = false;
                        None
                    }
                    t if t == Ev::SDL_WINDOWEVENT as u32 => {
                        let kind = event.window.event as u32;
                        let shown = [
                            Win::SDL_WINDOWEVENT_SHOWN,
                            Win::SDL_WINDOWEVENT_RESTORED,
                            Win::SDL_WINDOWEVENT_FOCUS_GAINED,
                            Win::SDL_WINDOWEVENT_EXPOSED,
                        ];
                        if kind == Win::SDL_WINDOWEVENT_MINIMIZED as u32 || kind == Win::SDL_WINDOWEVENT_HIDDEN as u32 {
                            visible = false;
                        } else if shown.iter().any(|k| *k as u32 == kind) {
                            if !visible {
                                // Volume, rede e apps podem ter mudado enquanto outro app estava na frente.
                                app.refresh();
                            }
                            visible = true;
                            app.dirty = true;
                        } else if kind == Win::SDL_WINDOWEVENT_SIZE_CHANGED as u32 {
                            let (w, h) = window.drawable_size();
                            if (w, h) != (gfx.width, gfx.height) {
                                gfx.resize(w, h);
                                app.apply_wallpaper(&gfx);
                            }
                        }
                        None
                    }
                    _ => None,
                }
            };
            if let Some(input) = input {
                visible = true;
                app.input(input, &gfx);
            }
            pending = unsafe { sdl::SDL_PollEvent(&mut event) } != 0;
        }
        while let Ok(event) = inbox.try_recv() {
            app.event(event, &mut gfx);
        }

        if app.editing.is_some() != typing {
            typing = !typing;
            unsafe { if typing { sdl::SDL_StartTextInput() } else { sdl::SDL_StopTextInput() } };
        }
        if !visible {
            continue;
        }
        app.tick(&gfx);
        let now_clock = read_clock();
        if now_clock.time != clock.time || now_clock.date != clock.date {
            clock = now_clock;
            app.dirty = true;
        }
        if !app.dirty && !animating {
            continue;
        }

        // Depois de um período parado, a animação começa do primeiro passo, não do meio.
        let dt = if animating { last_frame.elapsed().as_secs_f32().min(0.05) } else { 1.0 / 60.0 };
        last_frame = Instant::now();
        app.dirty = false;
        animating = app.animate(dt) | gfx.step_wallpaper(dt);
        view::draw(&mut app, &mut gfx, &clock);
        let layout = last_frame.elapsed();
        if app.repair_focus() {
            app.dirty = true;
        }
        if gfx.end() {
            app.dirty = true;
        }
        let cpu = last_frame.elapsed();
        unsafe { sdl::SDL_GL_SwapWindow(window.window) };
        if first_frame {
            first_frame = false;
            eprintln!("primeiro quadro em {} ms ({}x{})", started.elapsed().as_millis(), gfx.width, gfx.height);
        }
        if stats {
            let ms = |d: Duration| d.as_secs_f32() * 1e3;
            let total = ms(last_frame.elapsed());
            eprintln!("quadro: montagem {:.2} ms, cpu {:.2} ms, total {total:.2} ms", ms(layout), ms(cpu));
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("xavier-launcher: {e}");
        std::process::exit(1);
    }
}
