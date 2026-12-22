//! Cliente mínimo do Luna Bus (libluna-service2), carregado em tempo de execução.
//!
//! Cada conexão pertence a uma única thread, que itera o próprio contexto GLib. Isso evita criar um
//! processo `luna-send` por chamada.

use libc::{c_char, c_int, c_ulong, c_void};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ffi::{CStr, CString};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(6);
const HBCHANNEL_EXEC: &str = "luna://org.webosbrew.hbchannel.service/exec";

/// `LSError` do cabeçalho público luna-service2/lunaservice.h.
#[repr(C)]
struct LsError {
    code: c_int,
    message: *mut c_char,
    file: *const c_char,
    line: c_int,
    func: *const c_char,
    padding: *mut c_void,
    magic: c_ulong,
}

type Callback = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> bool;

struct Api {
    error_init: unsafe extern "C" fn(*mut LsError) -> bool,
    error_free: unsafe extern "C" fn(*mut LsError),
    register: unsafe extern "C" fn(*const c_char, *mut *mut c_void, *mut LsError) -> bool,
    attach: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut LsError) -> bool,
    #[allow(clippy::type_complexity)]
    call: unsafe extern "C" fn(
        *mut c_void,
        *const c_char,
        *const c_char,
        Callback,
        *mut c_void,
        *mut c_ulong,
        *mut LsError,
    ) -> bool,
    cancel: unsafe extern "C" fn(*mut c_void, c_ulong, *mut LsError) -> bool,
    payload: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    context_new: unsafe extern "C" fn() -> *mut c_void,
    iterate: unsafe extern "C" fn(*mut c_void, c_int) -> c_int,
}

impl Api {
    #[allow(clippy::missing_transmute_annotations)]
    fn load() -> Result<Self, String> {
        unsafe fn open(names: &[&CStr]) -> Result<*mut c_void, String> {
            names
                .iter()
                .map(|n| unsafe { libc::dlopen(n.as_ptr(), libc::RTLD_NOW) })
                .find(|h| !h.is_null())
                .ok_or_else(|| format!("biblioteca {:?} indisponível", names[0]))
        }
        macro_rules! sym {
            ($lib:expr, $name:literal) => {{
                let p = libc::dlsym($lib, $name.as_ptr());
                if p.is_null() {
                    return Err(format!("símbolo {:?} ausente", $name));
                }
                // SAFETY: as assinaturas em `Api` são as dos cabeçalhos públicos.
                std::mem::transmute::<*mut c_void, _>(p)
            }};
        }
        unsafe {
            let glib = open(&[c"libglib-2.0.so.0"])?;
            let ls = open(&[c"libluna-service2.so.3", c"libluna-service2.so"])?;
            Ok(Self {
                error_init: sym!(ls, c"LSErrorInit"),
                error_free: sym!(ls, c"LSErrorFree"),
                register: sym!(ls, c"LSRegister"),
                attach: sym!(ls, c"LSGmainContextAttach"),
                call: sym!(ls, c"LSCallOneReply"),
                cancel: sym!(ls, c"LSCallCancel"),
                payload: sym!(ls, c"LSMessageGetPayload"),
                context_new: sym!(glib, c"g_main_context_new"),
                iterate: sym!(glib, c"g_main_context_iteration"),
            })
        }
    }

    /// Executa uma função do LS2 convertendo o `LSError` em `Result`.
    fn check(&self, f: impl FnOnce(*mut LsError) -> bool) -> Result<(), String> {
        // SAFETY: LSError aceita ser zerado e é inicializado/liberado exatamente uma vez.
        unsafe {
            let mut error: LsError = std::mem::zeroed();
            (self.error_init)(&mut error);
            let result = if f(&mut error) {
                Ok(())
            } else if error.message.is_null() {
                Err(format!("erro {} no Luna Bus", error.code))
            } else {
                Err(CStr::from_ptr(error.message).to_string_lossy().into_owned())
            };
            (self.error_free)(&mut error);
            result
        }
    }
}

struct Pending {
    payload: unsafe extern "C" fn(*mut c_void) -> *const c_char,
    reply: Option<String>,
}

extern "C" fn on_reply(_handle: *mut c_void, message: *mut c_void, user: *mut c_void) -> bool {
    // SAFETY: `user` é o `Pending` da chamada em curso; se ela expira, a caixa é vazada de propósito.
    unsafe {
        let pending = &mut *user.cast::<Pending>();
        let text = (pending.payload)(message);
        if !text.is_null() {
            pending.reply = Some(CStr::from_ptr(text).to_string_lossy().into_owned());
        }
    }
    true
}

pub struct Luna {
    api: Api,
    handle: *mut c_void,
    context: *mut c_void,
    /// Métodos que a TV nega a apps comuns: vão direto pelo Homebrew Channel.
    needs_root: HashSet<String>,
}

impl Luna {
    /// A conexão vive enquanto a thread (isto é, o processo) viver.
    pub fn connect() -> Result<Self, String> {
        let api = Api::load()?;
        let context = unsafe { (api.context_new)() };
        let mut handle = null_mut();
        // Registro anônimo: o SDL já registra o app com o nome dele.
        api.check(|e| unsafe { (api.register)(std::ptr::null(), &mut handle, e) })?;
        api.check(|e| unsafe { (api.attach)(handle, context, e) })?;
        Ok(Self { api, handle, context, needs_root: HashSet::new() })
    }

    fn call_raw(&self, uri: &str, params: &Value) -> Result<Value, String> {
        let c_uri = CString::new(uri).map_err(|e| e.to_string())?;
        let c_params = CString::new(params.to_string()).map_err(|e| e.to_string())?;
        let pending = Box::into_raw(Box::new(Pending { payload: self.api.payload, reply: None }));
        let mut token = 0;
        let sent = self.api.check(|e| unsafe {
            (self.api.call)(self.handle, c_uri.as_ptr(), c_params.as_ptr(), on_reply, pending.cast(), &mut token, e)
        });
        if let Err(e) = sent {
            // SAFETY: a chamada não foi aceita, então o callback nunca será invocado.
            drop(unsafe { Box::from_raw(pending) });
            return Err(e);
        }
        let deadline = Instant::now() + TIMEOUT;
        loop {
            // SAFETY: só esta thread itera este contexto, e o callback roda dentro da iteração.
            let reply = unsafe {
                while (self.api.iterate)(self.context, 0) != 0 {}
                (*pending).reply.take()
            };
            if let Some(text) = reply {
                drop(unsafe { Box::from_raw(pending) });
                let value: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
                if value["returnValue"] == Value::Bool(false) {
                    return Err(value["errorText"].as_str().unwrap_or("chamada recusada").to_string());
                }
                return Ok(value);
            }
            if Instant::now() > deadline {
                let _ = self.api.check(|e| unsafe { (self.api.cancel)(self.handle, token, e) });
                return Err(format!("{uri}: sem resposta"));
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Roda um comando como root pelo serviço do Homebrew Channel e devolve o stdout.
    pub fn exec(&self, command: &str) -> Result<String, String> {
        let reply = self.call_raw(HBCHANNEL_EXEC, &json!({ "command": command }))?;
        reply["stdoutString"].as_str().map(str::to_string).ok_or_else(|| "exec sem saída".into())
    }

    /// Chamada Luna; se a permissão do app não bastar, repete como root pelo Homebrew Channel.
    pub fn call(&mut self, uri: &str, params: Value) -> Result<Value, String> {
        let denied = if self.needs_root.contains(uri) {
            None
        } else {
            match self.call_raw(uri, &params) {
                Ok(value) => return Ok(value),
                Err(e) => Some(e),
            }
        };
        let command = format!("luna-send -n 1 {uri} {}", shell_quote(&params.to_string()));
        let elevated = self.exec(&command).and_then(|out| {
            let value: Value = serde_json::from_str(out.trim()).map_err(|e| e.to_string())?;
            if value["returnValue"] == Value::Bool(false) {
                return Err(value["errorText"].as_str().unwrap_or("chamada recusada").to_string());
            }
            Ok(value)
        });
        match elevated {
            Ok(value) => {
                self.needs_root.insert(uri.to_string());
                Ok(value)
            }
            Err(e) => {
                let error = denied.unwrap_or(e);
                eprintln!("luna {uri}: {error}");
                Err(error)
            }
        }
    }
}

pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn quotes_survive_the_shell() {
        let nasty = r#"{"a":"d'água $(id) `x` \"q\""}"#;
        let out = std::process::Command::new("sh")
            .args(["-c", &format!("printf %s {}", super::shell_quote(nasty))])
            .output()
            .unwrap();
        assert_eq!(String::from_utf8(out.stdout).unwrap(), nasty);
    }
}
