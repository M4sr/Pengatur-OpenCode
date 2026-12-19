// Pengatur OpenCode 2.0 — aplikasi native all-in-one (Tauri 2 + Rust).
// Deteksi otomatis konfigurasi OpenCode, terapkan provider/model/API key
// langsung (tanpa berkas perantara), ganti key lama bersih, cabut provider,
// dan preset provider kustom pribadi yang tersimpan.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

// ---------- struktur data ----------

#[derive(Serialize, Clone, Default)]
pub struct ProviderTerpasang {
    pub id: String,
    pub nama: String,
    pub base_url: String,
    pub env: Vec<String>,
    pub models: Vec<String>,
    pub format: String,
    pub kontrol_terdeteksi: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct EnvTerdeteksi {
    pub nama: String,
    pub tersamar: String,
    pub berkas: String,
}

#[derive(Serialize, Clone, Default)]
pub struct KredensialTersimpan {
    pub provider: String,
    pub sumber: String,
    pub label: String,
    pub tersamar: String,
    pub aktif: bool,
}

#[derive(Serialize, Default)]
pub struct HasilDeteksi {
    pub home: String,
    pub config_path: String,
    pub config_ada: bool,
    pub format: String, // "v1" | "v2" | "baru"
    pub project_config: String,
    pub providers: Vec<ProviderTerpasang>,
    pub envs: Vec<EnvTerdeteksi>,
    pub kredensial_tersimpan: Vec<KredensialTersimpan>,
    pub opencode_ada: bool,
    pub opencode_versi: String,
    pub model_default: String,
    pub model_kecil: String,
    pub node_ada: bool,
    pub node_path: String,
    pub unlimited: InfoUnlimited,
    pub riwayat: Vec<Riwayat>,
}

#[derive(Serialize, Clone, Default)]
pub struct InfoUnlimited {
    pub terdeteksi: bool,
    pub plugin_terdaftar: bool,
    pub plugin_berkas: bool,
    pub identity: bool,
    pub snapshot: bool,
    pub snapshot_providers: Vec<String>,
    pub binary: String,
    pub watcher: bool,
    pub proxy: String,
    pub peringatan: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct Riwayat {
    pub waktu: u64,
    pub aksi: String,
    pub provider: String,
    pub pesan: String,
    pub cadangan: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
pub struct PresetKustom {
    pub id: String,
    pub nama: String,
    pub base: String,
    pub env: String,
    #[serde(default)]
    pub petunjuk: String,
    #[serde(default)]
    pub mode_kompatibel: bool,
}

#[derive(Deserialize, Clone)]
pub struct ModelPilihan {
    pub id: String,
    #[serde(default)]
    pub nama: String,
    #[serde(default)]
    pub context: Option<u64>,
    #[serde(default)]
    pub output: Option<u64>,
}

#[derive(Deserialize)]
pub struct PermintaanTerapkan {
    pub provider_id: String,
    pub nama: String,
    pub base_url: String,
    pub env_name: String,
    pub api_key: String,
    pub models: Vec<ModelPilihan>,
    #[serde(default)]
    pub model_default: String,
    #[serde(default)]
    pub model_kecil: String,
    #[serde(default)]
    pub uji_chat: bool,
    #[serde(default)]
    pub mode_kompatibel: bool,
}

#[derive(Serialize, Default)]
pub struct HasilTerapkan {
    pub ok: bool,
    pub pesan: String,
    pub config_path: String,
    pub cadangan: String,
    pub format: String,
    pub key_diganti: bool,
    pub uji: String,
    pub mode_kompatibel: bool,
    pub kontrol_dibersihkan: usize,
    pub diagnosis_kontrol: bool,
    pub key_tersimpan: String,
    pub key_tersimpan_ok: bool,
    pub unlimited: String,
    pub unlimited_ok: bool,
}

#[derive(Serialize)]
pub struct ModelInfo {
    pub id: String,
    pub nama: String,
    pub context: Option<u64>,
    pub output: Option<u64>,
}

// ---------- util ----------

fn di_windows() -> bool {
    cfg!(windows)
}

/// Nama berkas binary di platform ini ("opencode" / "opencode.exe").
fn nama_binary(nama: &str) -> String {
    if di_windows() {
        format!("{nama}.exe")
    } else {
        nama.to_string()
    }
}

/// Kandidat nama binary di satu folder: di Windows juga varian
/// .cmd/.bat (npm global memasang shim .cmd, mis. opencode-unlimited).
fn kandidat_binary(dir: &Path, nama: &str) -> Vec<PathBuf> {
    if di_windows() {
        vec![
            dir.join(format!("{nama}.exe")),
            dir.join(format!("{nama}.cmd")),
            dir.join(format!("{nama}.bat")),
            dir.join(nama),
        ]
    } else {
        vec![dir.join(nama)]
    }
}

/// Akar lokasi sistem: "/" di Linux, "C:\\" di Windows.
fn akar_sistem() -> PathBuf {
    if di_windows() {
        PathBuf::from("C:\\")
    } else {
        PathBuf::from("/")
    }
}

fn home_dir() -> PathBuf {
    // Windows: %USERPROFILE% adalah home; HOME hanya ada bila
    // pengguna memasangnya sendiri (Git Bash dll).
    let kunci = if di_windows() {
        ["USERPROFILE", "HOME"]
    } else {
        ["HOME", "USERPROFILE"]
    };
    for k in kunci {
        if let Ok(h) = std::env::var(k) {
            if !h.is_empty() {
                return PathBuf::from(h);
            }
        }
    }
    PathBuf::from("~")
}

fn config_dir(home: &Path) -> PathBuf {
    if let Ok(x) = std::env::var("XDG_CONFIG_HOME") {
        if !x.is_empty() {
            // Hanya hormati XDG bila di dalam HOME yang sama (aman untuk tes).
            let p = PathBuf::from(&x);
            if p.starts_with(home) {
                return p.join("opencode");
            }
        }
    }
    // Windows: OpenCode memakai %USERPROFILE%\.config\opencode;
    // sebagian pemasangan lama memakai %APPDATA%\opencode. Pakai
    // APPDATA hanya bila folder itu sudah ada dan yang utama belum.
    if di_windows() {
        let utama = home.join(".config").join("opencode");
        if !utama.is_dir() {
            if let Ok(appdata) = std::env::var("APPDATA") {
                let p = PathBuf::from(&appdata);
                if p.starts_with(home) && p.join("opencode").is_dir() {
                    return p.join("opencode");
                }
            }
            let tebakan = home.join("AppData").join("Roaming").join("opencode");
            if tebakan.is_dir() {
                return tebakan;
            }
        }
        return utama;
    }
    home.join(".config").join("opencode")
}

fn cari_config(home: &Path) -> (PathBuf, bool) {
    let dir = config_dir(home);
    for nama in ["opencode.json", "opencode.jsonc"] {
        let p = dir.join(nama);
        if p.is_file() {
            return (p, true);
        }
    }
    (dir.join("opencode.json"), false)
}

/// Lepas komentar // /* */ dan koma menggantung dari JSONC, sadar string.
pub fn strip_jsonc(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut dalam_string = false;
    let mut escape = false;
    while i < b.len() {
        let c = b[i];
        if dalam_string {
            out.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                dalam_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            dalam_string = true;
            out.push(c);
            i += 1;
        } else if c == '/' && i + 1 < b.len() && b[i + 1] == '/' {
            while i < b.len() && b[i] != '\n' {
                i += 1;
            }
        } else if c == '/' && i + 1 < b.len() && b[i + 1] == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
        } else {
            out.push(c);
            i += 1;
        }
    }
    // koma menggantung sebelum } atau ]
    let b: Vec<char> = out.chars().collect();
    let mut hasil = String::with_capacity(out.len());
    let mut dalam_string = false;
    let mut escape = false;
    for (idx, &c) in b.iter().enumerate() {
        if dalam_string {
            hasil.push(c);
            if escape {
                escape = false;
            } else if c == '\\' {
                escape = true;
            } else if c == '"' {
                dalam_string = false;
            }
            continue;
        }
        if c == '"' {
            dalam_string = true;
            hasil.push(c);
            continue;
        }
        if c == ',' {
            let mut j = idx + 1;
            while j < b.len() && b[j].is_whitespace() {
                j += 1;
            }
            if j < b.len() && (b[j] == '}' || b[j] == ']') {
                continue;
            }
        }
        hasil.push(c);
    }
    hasil
}

fn baca_config(path: &Path) -> Result<Value, String> {
    if !path.is_file() {
        return Ok(json!({}));
    }
    let teks = std::fs::read_to_string(path)
        .map_err(|e| format!("Tidak bisa membaca {}: {e}", path.display()))?;
    if teks.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&strip_jsonc(&teks)).map_err(|e| {
        format!(
            "Konfigurasi lama di {} tidak valid ({e}). Perbaiki atau pindahkan berkas itu dulu, aplikasinya tidak mengubah apa pun.",
            path.display()
        )
    })
}

fn format_dari(cfg: &Value) -> &'static str {
    if cfg.get("providers").map(|v| v.is_object()).unwrap_or(false) {
        "v2"
    } else if cfg.get("provider").map(|v| v.is_object()).unwrap_or(false) {
        "v1"
    } else {
        "baru"
    }
}

fn samarkan(key: &str) -> String {
    let k = key.trim();
    let n = k.chars().count();
    if n == 0 {
        return "(kosong)".into();
    }
    if n <= 6 {
        return "••••••".into();
    }
    let awal: String = k.chars().take(3).collect();
    let akhir: String = k.chars().skip(n - 2).collect();
    format!("{awal}•••{akhir}")
}

/// Baris env yang dikenali: export NAMA=nilai / NAMA=nilai
fn parse_baris_env(baris: &str) -> Option<(String, String)> {
    let t = baris.trim();
    if t.starts_with('#') {
        return None;
    }
    let t = t.strip_prefix("export ").map(|s| s.trim()).unwrap_or(t);
    let (nama, nilai) = t.split_once('=')?;
    let nama = nama.trim();
    if nama.is_empty()
        || !nama
            .chars()
            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        || nama.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true)
    {
        return None;
    }
    let mut v = nilai.trim().to_string();
    if (v.starts_with('"') && v.ends_with('"') && v.len() >= 2)
        || (v.starts_with('\'') && v.ends_with('\'') && v.len() >= 2)
    {
        v = v[1..v.len() - 1].to_string();
    }
    Some((nama.to_string(), v))
}

/// Parsing keluaran `reg query HKCU\\Environment` (Windows):
/// baris "    NAMA    REG_SZ    nilai" / REG_EXPAND_SZ.
pub fn parse_reg_query(teks: &str) -> Vec<(String, String)> {
    let mut hasil = Vec::new();
    for baris in teks.lines() {
        let t = baris.trim();
        for tipe in ["REG_EXPAND_SZ", "REG_SZ"] {
            if let Some(pos) = t.find(tipe) {
                let nama = t[..pos].trim().to_string();
                let nilai = t[pos + tipe.len()..].trim().to_string();
                if !nama.is_empty() && !nama.contains(' ') {
                    hasil.push((nama, nilai));
                }
                break;
            }
        }
    }
    hasil
}

/// Semua env pengguna dari registry HKCU\\Environment (Windows).
#[cfg(windows)]
fn env_registry() -> Vec<(String, String)> {
    Command::new("reg")
        .args(["query", r"HKCU\Environment"])
        .output()
        .map(|o| parse_reg_query(&String::from_utf8_lossy(&o.stdout)))
        .unwrap_or_default()
}

fn pindai_env(home: &Path) -> Vec<EnvTerdeteksi> {
    let mut hasil = Vec::new();
    #[cfg(windows)]
    {
        let _ = home;
        for (nama, nilai) in env_registry() {
            if nama.contains("API_KEY") || nama.contains("TOKEN") {
                hasil.push(EnvTerdeteksi {
                    nama,
                    tersamar: samarkan(&nilai),
                    berkas: r"Registry HKCU\Environment".to_string(),
                });
            }
        }
        return hasil;
    }
    #[allow(unreachable_code)]
    for berkas in [".bashrc", ".profile"] {
        let path = home.join(berkas);
        if let Ok(teks) = std::fs::read_to_string(&path) {
            for baris in teks.lines() {
                if let Some((nama, nilai)) = parse_baris_env(baris) {
                    if nama.contains("API_KEY") || nama.contains("TOKEN") {
                        hasil.push(EnvTerdeteksi {
                            nama,
                            tersamar: samarkan(&nilai),
                            berkas: berkas.to_string(),
                        });
                    }
                }
            }
        }
    }
    hasil
}

fn escape_single_quote(s: &str) -> String {
    s.replace('\'', "'\\''")
}

/// Ganti/tulis env di berkas shell: hapus semua baris lama nama itu,
/// tambahkan tepat satu baris baru. Mengembalikan true bila ada yang diganti.
fn tulis_env_ke_berkas(path: &Path, nama: &str, nilai: &str) -> Result<bool, String> {
    let lama = std::fs::read_to_string(path).unwrap_or_default();
    let mut diganti = false;
    let mut baris_baru: Vec<String> = Vec::new();
    for baris in lama.lines() {
        if let Some((n, _)) = parse_baris_env(baris) {
            if n == nama {
                diganti = true;
                continue;
            }
        }
        baris_baru.push(baris.to_string());
    }
    // buang baris kosong menggantung di akhir
    while baris_baru.last().map(|b| b.trim().is_empty()).unwrap_or(false) {
        baris_baru.pop();
    }
    baris_baru.push(format!("export {nama}='{}'", escape_single_quote(nilai)));
    let isi = baris_baru.join("\n") + "\n";
    std::fs::write(path, isi).map_err(|e| format!("Tidak bisa menulis {}: {e}", path.display()))?;
    Ok(diganti)
}

/// Tulis env key ke tempat yang dibaca terminal baru: registry
/// HKCU\\Environment di Windows (setara setx, tanpa batas 1024
/// karakter setx), .bashrc (+.profile bila ada baris lama) di Linux.
/// Mengembalikan true bila key lama terganti.
fn tulis_env_pengguna(home: &Path, nama: &str, nilai: &str) -> Result<bool, String> {
    #[cfg(windows)]
    {
        let _ = home;
        let lama_ada = env_registry().iter().any(|(n, _)| n == nama);
        let out = Command::new("reg")
            .args([
                "add",
                r"HKCU\Environment",
                "/v",
                nama,
                "/t",
                "REG_SZ",
                "/d",
                nilai,
                "/f",
            ])
            .output()
            .map_err(|e| format!("Tidak bisa menulis env {nama} ke registry: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "Menulis env {nama} ke registry gagal: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        std::env::set_var(nama, nilai);
        return Ok(lama_ada);
    }
    #[allow(unreachable_code)]
    {
        let mut diganti = tulis_env_ke_berkas(&home.join(".bashrc"), nama, nilai)?;
        let profile = home.join(".profile");
        let ada_di_profile = std::fs::read_to_string(&profile)
            .map(|t| {
                t.lines()
                    .any(|b| parse_baris_env(b).map(|(n, _)| n == nama).unwrap_or(false))
            })
            .unwrap_or(false);
        if ada_di_profile {
            diganti = tulis_env_ke_berkas(&profile, nama, nilai)? || diganti;
        }
        Ok(diganti)
    }
}

/// Hapus env key dari registry (Windows) / berkas shell (Linux).
fn hapus_env_pengguna(home: &Path, nama: &str) -> bool {
    #[cfg(windows)]
    {
        let _ = home;
        let ada = env_registry().iter().any(|(n, _)| n == nama);
        if ada {
            let _ = Command::new("reg")
                .args(["delete", r"HKCU\Environment", "/v", nama, "/f"])
                .output();
            std::env::remove_var(nama);
        }
        return ada;
    }
    #[allow(unreachable_code)]
    {
        let mut terhapus = hapus_env_dari_berkas(&home.join(".bashrc"), nama);
        terhapus = hapus_env_dari_berkas(&home.join(".profile"), nama) || terhapus;
        terhapus
    }
}

fn hapus_env_dari_berkas(path: &Path, nama: &str) -> bool {
    let lama = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(_) => return false,
    };
    let mut dihapus = false;
    let baris: Vec<&str> = lama
        .lines()
        .filter(|b| match parse_baris_env(b) {
            Some((n, _)) if n == nama => {
                dihapus = true;
                false
            }
            _ => true,
        })
        .collect();
    if dihapus {
        let _ = std::fs::write(path, baris.join("\n") + "\n");
    }
    dihapus
}

fn cadangan(path: &Path) -> String {
    if !path.is_file() {
        return String::new();
    }
    let detik = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let tujuan = path.with_extension(format!("json.cadangan-{detik}"));
    match std::fs::copy(path, &tujuan) {
        Ok(_) => tujuan.display().to_string(),
        Err(_) => String::new(),
    }
}


/// Mode kompatibilitas model guest: OpenCode 2 otomatis memberi variant
/// reasoning (low/medium/high) ke model OpenAI-compatible kustom, dan
/// memilih variant itu mengirim reasoning_effort. Model guest/gratis
/// Inferway menolak kontrol tersebut ("The requested control is not
/// supported for this guest model"), jadi untuk Inferway mode ini selalu
/// aktif; provider lain bisa menyalakannya lewat saklar di UI.
pub fn mode_kompatibel_efektif(req: &PermintaanTerapkan) -> bool {
    if req.mode_kompatibel {
        return true;
    }
    let id = sanitasi_id(&req.provider_id);
    let base = req.base_url.trim().to_lowercase();
    id == "inferway" || base.contains("inferway.ai")
}

const KUNCI_KONTROL: [&str; 6] = [
    "variants",
    "variant",
    "reasoningEffort",
    "reasoning_effort",
    "reasoning",
    "thinking",
];

/// Hitung kontrol reasoning/variant di sebuah nilai JSON, rekursif.
/// capabilities.reasoning.supported=false adalah penanda mode
/// kompatibilitas itu sendiri, bukan kontrol, jadi tidak dihitung.
pub fn hitung_kontrol(v: &Value) -> usize {
    match v {
        Value::Object(map) => {
            let mut n = 0;
            for (k, val) in map {
                if k == "capabilities" {
                    if let Some(r) = val.get("reasoning") {
                        let mati = r
                            .get("supported")
                            .and_then(|x| x.as_bool())
                            .map(|b| !b)
                            .unwrap_or(false);
                        if !mati {
                            n += 1;
                        }
                    }
                    continue;
                }
                if KUNCI_KONTROL.contains(&k.as_str()) {
                    n += 1;
                } else {
                    n += hitung_kontrol(val);
                }
            }
            n
        }
        Value::Array(a) => a.iter().map(hitung_kontrol).sum(),
        _ => 0,
    }
}

/// Bersihkan variant/reasoningEffort dari agent yang memakai provider ini
/// (atau tanpa model, yang berarti mengikuti model default baru provider
/// ini). Provider/agent lain tidak disentuh. Mengembalikan jumlah kunci
/// yang dihapus.
pub fn bersihkan_kontrol_agent(cfg: &mut Value, provider_id: &str) -> usize {
    let mut dihapus = 0;
    for kunci_agent in ["agent", "agents"] {
        if let Some(agents) = cfg.get_mut(kunci_agent).and_then(|v| v.as_object_mut()) {
            for (_nama, agent) in agents.iter_mut() {
                let Some(obj) = agent.as_object_mut() else { continue };
                let model_agent = obj.get("model").and_then(|v| v.as_str()).unwrap_or("");
                let memakai_provider = model_agent.is_empty()
                    || model_agent.starts_with(&format!("{provider_id}/"));
                if !memakai_provider {
                    continue;
                }
                for kunci in ["variant", "reasoningEffort", "reasoning_effort", "thinking"] {
                    if obj.remove(kunci).is_some() {
                        dihapus += 1;
                    }
                }
                if let Some(opts) = obj.get_mut("options").and_then(|v| v.as_object_mut()) {
                    for kunci in ["variant", "reasoningEffort", "reasoning_effort", "thinking"] {
                        if opts.remove(kunci).is_some() {
                            dihapus += 1;
                        }
                    }
                }
            }
        }
    }
    dihapus
}

fn providers_dari(cfg: &Value) -> Vec<ProviderTerpasang> {
    let mut hasil = Vec::new();
    for (kunci, format) in [("providers", "v2"), ("provider", "v1")] {
        if let Some(map) = cfg.get(kunci).and_then(|v| v.as_object()) {
            for (id, p) in map {
                let nama = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or(id)
                    .to_string();
                let base_url = p
                    .get("settings")
                    .and_then(|s| s.get("baseURL"))
                    .or_else(|| p.get("options").and_then(|s| s.get("baseURL")))
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let mut env: Vec<String> = p
                    .get("env")
                    .and_then(|v| v.as_array())
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(|s| s.to_string()))
                            .collect()
                    })
                    .unwrap_or_default();
                // apiKey "{env:NAMA}" gaya V1
                if let Some(ak) = p
                    .get("options")
                    .and_then(|s| s.get("apiKey"))
                    .or_else(|| p.get("settings").and_then(|s| s.get("apiKey")))
                    .and_then(|v| v.as_str())
                {
                    if let Some(n) = ak
                        .strip_prefix("{env:")
                        .and_then(|s| s.strip_suffix('}'))
                    {
                        if !env.iter().any(|e| e == n) {
                            env.push(n.to_string());
                        }
                    }
                }
                let models = p
                    .get("models")
                    .and_then(|v| v.as_object())
                    .map(|m| m.keys().cloned().collect())
                    .unwrap_or_default();
                let kontrol_terdeteksi = hitung_kontrol(p) > 0;
                hasil.push(ProviderTerpasang {
                    id: id.clone(),
                    nama,
                    base_url,
                    env,
                    models,
                    format: format.to_string(),
                    kontrol_terdeteksi,
                });
            }
        }
    }
    hasil.sort_by(|a, b| a.id.cmp(&b.id));
    hasil
}

fn versi_opencode() -> (bool, String) {
    let binary = cari_binary_opencode(&home_dir(), None, &akar_sistem())
        .unwrap_or_else(|| PathBuf::from(nama_binary("opencode")));
    match Command::new(&binary).arg("--version").output() {
        Ok(out) => {
            let teks = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let teks = if teks.is_empty() {
                String::from_utf8_lossy(&out.stderr).trim().to_string()
            } else {
                teks
            };
            (true, teks.lines().next().unwrap_or("").to_string())
        }
        Err(_) => (false, String::new()),
    }
}


// ---------- kredensial tersimpan (/connect) ----------
// Key tersimpan dari /connect / auth login menang atas environment
// variable di OpenCode 1 maupun 2, jadi mengganti env saja tidak cukup:
// key lama tersimpan harus diganti/dibersihkan supaya key baru berlaku.

fn data_dir(home: &Path) -> PathBuf {
    if let Ok(x) = std::env::var("XDG_DATA_HOME") {
        if !x.is_empty() {
            let p = PathBuf::from(&x);
            if p.starts_with(home) {
                return p;
            }
        }
    }
    home.join(".local").join("share")
}

fn auth_json_path(home: &Path) -> PathBuf {
    let utama = data_dir(home).join("opencode").join("auth.json");
    if utama.is_file() {
        return utama;
    }
    // Windows: sebagian pemasangan menyimpan di %LOCALAPPDATA%\opencode.
    if di_windows() {
        let lokal = home
            .join("AppData")
            .join("Local")
            .join("opencode")
            .join("auth.json");
        if lokal.is_file() {
            return lokal;
        }
    }
    utama
}

fn baca_auth_json(home: &Path) -> Map<String, Value> {
    let path = auth_json_path(home);
    std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&strip_jsonc(&t)).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn kredensial_dari_auth_json(home: &Path) -> Vec<KredensialTersimpan> {
    baca_auth_json(home)
        .iter()
        .filter_map(|(provider, entri)| {
            let key = entri.get("key").and_then(|v| v.as_str())?;
            if key.trim().is_empty() {
                return None;
            }
            Some(KredensialTersimpan {
                provider: provider.clone(),
                sumber: "auth.json".into(),
                label: String::new(),
                tersamar: samarkan(key),
                aktif: true,
            })
        })
        .collect()
}

/// Parsing keluaran `opencode auth list --format json` (OpenCode 2).
/// Hanya entri tersimpan (stored) yang diambil; entri environment
/// dilewati karena itu env yang memang kita kelola. Key tidak pernah
/// disimpan/ditampilkan utuh, langsung disamarkan.
pub fn parse_auth_list(teks: &str) -> Vec<KredensialTersimpan> {
    let Ok(v) = serde_json::from_str::<Value>(teks) else {
        return Vec::new();
    };
    let daftar: Vec<Value> = if let Some(a) = v.as_array() {
        a.clone()
    } else if let Some(obj) = v.as_object() {
        ["providers", "accounts", "credentials", "items", "data"]
            .iter()
            .find_map(|k| obj.get(*k).and_then(|x| x.as_array()).cloned())
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    daftar
        .iter()
        .filter_map(|e| {
            let tipe = e
                .get("type")
                .or_else(|| e.get("source"))
                .or_else(|| e.get("kind"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_lowercase();
            let stored_flag = e.get("stored").and_then(|x| x.as_bool()).unwrap_or(false);
            let tersimpan = stored_flag
                || tipe == "stored"
                || tipe == "api"
                || tipe == "oauth"
                || tipe == "key";
            if !tersimpan || tipe == "environment" || tipe == "env" {
                return None;
            }
            let provider = e
                .get("provider")
                .or_else(|| e.get("providerId"))
                .or_else(|| e.get("provider_id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            if provider.is_empty() {
                return None;
            }
            let label = e
                .get("label")
                .or_else(|| e.get("name"))
                .or_else(|| e.get("account"))
                .or_else(|| e.get("id"))
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .to_string();
            let tersamar = e
                .get("key")
                .and_then(|x| x.as_str())
                .map(samarkan)
                .unwrap_or_else(|| "••••••".into());
            let aktif = e
                .get("active")
                .or_else(|| e.get("isActive"))
                .or_else(|| e.get("current"))
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            Some(KredensialTersimpan {
                provider,
                sumber: "opencode auth".into(),
                label,
                tersamar,
                aktif,
            })
        })
        .collect()
}

fn auth_list(home: &Path, binary: &Path) -> Result<Vec<KredensialTersimpan>, String> {
    let out = Command::new(binary)
        .args(["auth", "list", "--format", "json"])
        .env("HOME", home)
            .env("USERPROFILE", home)
        .env_remove("XDG_DATA_HOME")
        .output()
        .map_err(|e| format!("tidak bisa menjalankan opencode auth list: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() {
            "opencode auth list gagal".into()
        } else {
            err
        });
    }
    Ok(parse_auth_list(&String::from_utf8_lossy(&out.stdout)))
}

fn tulis_0600(path: &Path, isi: &str) -> Result<(), String> {
    std::fs::write(path, isi)
        .map_err(|e| format!("Tidak bisa menulis {}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

/// Ganti/bersihkan kredensial tersimpan provider ini supaya key baru
/// (lewat env/service env) yang menang. key_baru Some = ganti (V1:
/// auth.json diperbarui; V2: akun tersimpan lama di-logout), None =
/// cabut. Mengembalikan (laporan manusiawi, berhasil).
pub fn bersihkan_kredensial_tersimpan(
    home: &Path,
    provider_id: &str,
    key_baru: Option<&str>,
    format: &str,
    binary: Option<&Path>,
) -> (String, bool) {
    let mut laporan: Vec<String> = Vec::new();
    let mut ok = true;
    // V1 (dan sisa auth.json): perbarui entri provider ini saja.
    let path = auth_json_path(home);
    if path.is_file() {
        let mut map = baca_auth_json(home);
        if map.contains_key(provider_id) {
            let cadangan_auth = cadangan(&path);
            match key_baru {
                Some(key) if !key.trim().is_empty() => {
                    map.insert(
                        provider_id.to_string(),
                        json!({"type": "api", "key": key.trim()}),
                    );
                }
                _ => {
                    map.remove(provider_id);
                }
            }
            let isi = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default() + "\n";
            match tulis_0600(&path, &isi) {
                Ok(()) => laporan.push(format!(
                    "Key tersimpan lama di auth.json sudah {} (izin 0600{}).",
                    if key_baru.map(|k| !k.trim().is_empty()).unwrap_or(false) {
                        "diganti key baru"
                    } else {
                        "dihapus"
                    },
                    if cadangan_auth.is_empty() {
                        String::new()
                    } else {
                        format!(", cadangan {cadangan_auth}")
                    }
                )),
                Err(e) => {
                    ok = false;
                    laporan.push(format!(
                        "Peringatan: key tersimpan lama di auth.json gagal dibersihkan ({e}). Key lama itu mungkin masih menang atas key baru."
                    ));
                }
            }
        }
    }
    // V2: logout tiap akun tersimpan provider ini lewat CLI resmi.
    // Database tidak diedit manual, auth login interaktif tidak dipakai,
    // auth export tidak pernah dijalankan (mencetak rahasia).
    if format == "v2" {
        if let Some(binary) = binary {
            match auth_list(home, binary) {
                Ok(daftar) => {
                    for entri in daftar.iter().filter(|k| k.provider == provider_id) {
                        let target = if entri.label.is_empty() {
                            provider_id
                        } else {
                            entri.label.as_str()
                        };
                        let hasil = Command::new(binary)
                            .args(["auth", "logout", provider_id, target])
                            .env("HOME", home)
            .env("USERPROFILE", home)
                            .env_remove("XDG_DATA_HOME")
                            .output();
                        match hasil {
                            Ok(out) if out.status.success() => {
                                laporan.push(format!(
                                    "Key tersimpan lama{} sudah dibersihkan (opencode auth logout).",
                                    if entri.label.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" “{}”", entri.label)
                                    }
                                ));
                            }
                            Ok(out) => {
                                ok = false;
                                let err =
                                    String::from_utf8_lossy(&out.stderr).trim().to_string();
                                laporan.push(format!(
                                    "Peringatan: gagal membersihkan key tersimpan lama{} lewat opencode auth logout{}. Key lama itu mungkin masih menang atas key baru; jalankan manual: opencode auth logout {provider_id} {target}",
                                    if entri.label.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" “{}”", entri.label)
                                    },
                                    if err.is_empty() {
                                        String::new()
                                    } else {
                                        format!(" ({err})")
                                    }
                                ));
                            }
                            Err(e) => {
                                ok = false;
                                laporan.push(format!(
                                    "Peringatan: opencode auth logout tidak bisa dijalankan ({e}). Key tersimpan lama mungkin masih menang atas key baru."
                                ));
                            }
                        }
                    }
                }
                Err(e) => {
                    // auth list gagal bukan berarti ada key tersimpan;
                    // laporkan sebagai peringatan jujur, bukan sukses diam.
                    laporan.push(format!(
                        "Catatan: kredensial tersimpan OpenCode 2 tidak bisa diperiksa ({e}). Bila kamu pernah /connect provider ini, key tersimpan lama mungkin masih menang."
                    ));
                }
            }
        }
    }
    (laporan.join("\n"), ok)
}


// ---------- OpenCode-Unlimited ----------
// Repo Tazmyan/OpenCode-Unlimited memasang shield plugin (terdaftar di
// config sebagai ./plugins/unlimited-shield), identity.json /
// unlimited-identity.json, state unlimited.json (proxy pool + bridge),
// proxy service env (HTTPS_PROXY dll lewat opencode service set env),
// watcher/bridge, dan (varian token) snapshot auth.json yang bisa
// dipulihkan (token restore) — snapshot lama dapat mengembalikan key
// lama sesudah Pengatur membersihkannya. Deteksi + netralisasi di sini
// tidak menghapus data pengguna: snapshot dicadangkan lalu entri
// provider target diperbarui/dihapus; nonaktif memakai cara resmi
// `opencode-unlimited off`.
//
// Binary opencode-unlimited adalah skrip Node (shebang `env node`),
// sedangkan aplikasi GUI yang dibuka dari menu Mint mewarisi PATH
// minimal sehingga Node dari nvm/volta/fnm/mise/asdf tidak terlihat
// dan `off` gagal dengan "'node': No such file or directory".
// Pengguna tidak boleh disuruh memasang Node manual: aplikasi
// mencari Node di semua lokasi umum, menyuntikkan foldernya ke PATH
// anak proses, dan bila Node benar-benar tidak ada (atau `off`
// tetap gagal karena node tidak ditemukan) menonaktifkan Unlimited
// secara native dari Rust meniru perilaku resmi `off`.

fn cari_binary_unlimited(home: &Path) -> Option<PathBuf> {
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            // Di tes, PATH bisa menunjuk HOME sementara; di pemakaian
            // nyata PATH pengguna memang tempat binary-nya berada.
            for kandidat in kandidat_binary(&dir, "opencode-unlimited") {
                if kandidat.is_file() {
                    return Some(kandidat);
                }
            }
        }
    }
    for folder in [
        home.join(".local/bin"),
        home.join("bin"),
        home.join(".opencode/bin"),
        // Windows: shim npm global + folder pemasangan Unlimited
        home.join("AppData/Roaming/npm"),
        home.join("AppData/Local/opencode-unlimited"),
        home.join(".opencode-unlimited/bin"),
    ] {
        for kandidat in kandidat_binary(&folder, "opencode-unlimited") {
            if kandidat.is_file() {
                return Some(kandidat);
            }
        }
    }
    None
}

/// Berkas ada dan bisa dieksekusi (bit execute mana pun menyala).
fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .map(|m| m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Kunci urut versi dari nama folder versi, mis. "v20.11.1" -> (20,11,1).
/// Nama tanpa angka jadi (0,0,0) sehingga kalah dari versi mana pun.
fn kunci_versi(nama: &str) -> (u64, u64, u64) {
    let bersih = nama.trim().trim_start_matches('v').trim_start_matches('V');
    let mut bagian = bersih.split(|c: char| !c.is_ascii_digit());
    let ambil = |b: &mut dyn Iterator<Item = &str>| {
        b.next()
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0)
    };
    let mayor = ambil(&mut bagian);
    let minor = ambil(&mut bagian);
    let patch = ambil(&mut bagian);
    (mayor, minor, patch)
}

/// Cari `node` di bawah folder versi pengelola versi (nvm/fnm/mise/
/// asdf): pola <induk>/<versi>/<ekor>/node, versi tertinggi yang
/// executable yang dipilih.
fn node_versi_tertinggi(induk: &Path, ekor: &Path) -> Option<PathBuf> {
    let mut kandidat: Vec<((u64, u64, u64), String, PathBuf)> = Vec::new();
    if let Ok(entri) = std::fs::read_dir(induk) {
        for e in entri.flatten() {
            let nama = e.file_name().to_string_lossy().to_string();
            let calon = e.path().join(ekor).join(nama_binary("node"));
            if executable(&calon) {
                kandidat.push((kunci_versi(&nama), nama, calon));
            }
        }
    }
    kandidat.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    kandidat.into_iter().next().map(|(_, _, p)| p)
}

/// Cari Node.js di semua lokasi umum, bukan cuma PATH proses GUI
/// yang minimal. `path_env` adalah PATH yang diperiksa (None =
/// PATH proses ini), `sistem` adalah akar lokasi sistem ("/" di
/// pemakaian nyata; folder sementara di tes supaya mesin tes yang
/// punya /usr/bin/node tidak mengotori hasil). Hanya berkas yang
/// ada dan executable yang diterima.
pub fn cari_node_di(home: &Path, path_env: Option<&str>, sistem: &Path) -> Option<PathBuf> {
    // 1. PATH
    let path_milik;
    let path_teks: &str = match path_env {
        Some(p) => p,
        None => {
            path_milik = std::env::var("PATH").unwrap_or_default();
            &path_milik
        }
    };
    for dir in std::env::split_paths(path_teks) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let calon = dir.join(nama_binary("node"));
        if executable(&calon) {
            return Some(calon);
        }
    }
    // 2. Pengelola versi + lokasi tetap di HOME, urut: nvm (versi
    // tertinggi), volta, fnm, mise, asdf, ~/.local/bin, ~/bin.
    if let Some(p) = node_versi_tertinggi(&home.join(".nvm/versions/node"), Path::new("bin")) {
        return Some(p);
    }
    let volta = home.join(".volta/bin/node");
    if executable(&volta) {
        return Some(volta);
    }
    for (induk, ekor) in [
        (
            home.join(".local/share/fnm/node-versions"),
            PathBuf::from("installation/bin"),
        ),
        (
            home.join(".fnm/node-versions"),
            PathBuf::from("installation/bin"),
        ),
        (
            home.join(".local/share/mise/installs/node"),
            PathBuf::from("bin"),
        ),
        (home.join(".asdf/installs/nodejs"), PathBuf::from("bin")),
    ] {
        if let Some(p) = node_versi_tertinggi(&induk, &ekor) {
            return Some(p);
        }
    }
    for calon in [
        home.join(".local/bin").join(nama_binary("node")),
        home.join("bin").join(nama_binary("node")),
    ] {
        if executable(&calon) {
            return Some(calon);
        }
    }
    // 3b. Windows: nvm-windows (%APPDATA%\nvm\vX\node.exe),
    // fnm (%LOCALAPPDATA%\fnm), volta, scoop, Program Files,
    // Chocolatey. `sistem` adalah akar drive di pemakaian nyata.
    if di_windows() {
        if let Some(p) = node_versi_tertinggi(
            &home.join("AppData/Roaming/nvm"),
            Path::new(""),
        ) {
            return Some(p);
        }
        for (induk, ekor) in [
            (
                home.join("AppData/Local/fnm/node-versions"),
                PathBuf::from("installation"),
            ),
            (
                home.join("AppData/Local/mise/installs/node"),
                PathBuf::new(),
            ),
        ] {
            if let Some(p) = node_versi_tertinggi(&induk, &ekor) {
                return Some(p);
            }
        }
        for calon in [
            home.join("scoop/apps/nodejs/current/node.exe"),
            home.join("scoop/shims/node.exe"),
            sistem.join("Program Files/nodejs/node.exe"),
            sistem.join("Program Files (x86)/nodejs/node.exe"),
            sistem.join("ProgramData/chocolatey/bin/node.exe"),
        ] {
            if executable(&calon) {
                return Some(calon);
            }
        }
    }
    // 4. Lokasi sistem
    for calon in [
        sistem.join("usr/local/bin/node"),
        sistem.join("usr/bin/node"),
    ] {
        if executable(&calon) {
            return Some(calon);
        }
    }
    // /opt/node*/bin/node (versi tertinggi bila beberapa)
    if let Ok(entri) = std::fs::read_dir(sistem.join("opt")) {
        let mut kandidat: Vec<((u64, u64, u64), String, PathBuf)> = Vec::new();
        for e in entri.flatten() {
            let nama = e.file_name().to_string_lossy().to_string();
            if !nama.to_lowercase().starts_with("node") {
                continue;
            }
            let calon = e.path().join("bin/node");
            if executable(&calon) {
                kandidat.push((kunci_versi(&nama), nama, calon));
            }
        }
        kandidat.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        if let Some((_, _, p)) = kandidat.into_iter().next() {
            return Some(p);
        }
    }
    let snap = sistem.join("snap/bin/node");
    if executable(&snap) {
        return Some(snap);
    }
    None
}

/// Cari Node.js untuk pemakaian nyata (PATH proses + akar sistem).
pub fn cari_node(home: &Path) -> Option<PathBuf> {
    cari_node_di(home, None, &akar_sistem())
}

/// PATH anak proses: folder Node dan folder binary Unlimited di
/// depan, lalu PATH asal (atau PATH minimal sistem bila kosong),
/// supaya shebang `env node` ketemu walau GUI dibuka dari menu.
fn path_anak_proses(
    node: Option<&Path>,
    binary_unlimited: Option<&Path>,
    path_asal: Option<&str>,
) -> String {
    let mut folder: Vec<PathBuf> = Vec::new();
    let mut tambah = |p: Option<&Path>| {
        if let Some(dir) = p.and_then(|x| x.parent()) {
            if !dir.as_os_str().is_empty() && !folder.iter().any(|f| f == dir) {
                folder.push(dir.to_path_buf());
            }
        }
    };
    tambah(node);
    tambah(binary_unlimited);
    let asal = path_asal
        .map(|s| s.to_string())
        .unwrap_or_else(|| std::env::var("PATH").unwrap_or_default());
    for dir in std::env::split_paths(&asal) {
        if !dir.as_os_str().is_empty() && !folder.contains(&dir) {
            folder.push(dir);
        }
    }
    if folder.is_empty() {
        if di_windows() {
            folder.push(PathBuf::from(r"C:\Windows\System32"));
            folder.push(PathBuf::from(r"C:\Windows"));
        } else {
            folder.push(PathBuf::from("/usr/local/bin"));
            folder.push(PathBuf::from("/usr/bin"));
            folder.push(PathBuf::from("/bin"));
        }
    }
    std::env::join_paths(&folder)
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|_| {
            if di_windows() {
                r"C:\Windows\System32;C:\Windows".into()
            } else {
                "/usr/local/bin:/usr/bin:/bin".into()
            }
        })
}

/// Binary ini skrip Node (shebang menyebut node)? Binary terkompilasi
/// atau skrip shell tidak butuh Node untuk jalan.
fn binary_butuh_node(binary: &Path) -> bool {
    let ext = binary
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if ext == "exe" {
        return false;
    }
    if ext == "cmd" || ext == "bat" {
        // Shim npm Windows memanggil node.exe di sebelahnya.
        return std::fs::read_to_string(binary)
            .map(|t| t.to_lowercase().contains("node"))
            .unwrap_or(true);
    }
    use std::io::Read;
    let mut berkas = match std::fs::File::open(binary) {
        Ok(f) => f,
        Err(_) => return true,
    };
    let mut buf = [0u8; 256];
    let n = berkas.read(&mut buf).unwrap_or(0);
    let awal = String::from_utf8_lossy(&buf[..n]);
    let baris = awal.lines().next().unwrap_or("");
    baris.starts_with("#!") && baris.to_lowercase().contains("node")
}

/// Kegagalan `off` ini karena node tidak ditemukan?
fn gagal_karena_node(teks: &str) -> bool {
    let t = teks.to_lowercase();
    t.contains("node")
        && (t.contains("no such file")
            || t.contains("not found")
            || t.contains("cannot find")
            || t.contains("is not recognized")
            || t.contains("tidak ditemukan"))
}

/// Samarkan kredensial URL (user:pass@) di teks bebas sebelum
/// ditampilkan, supaya key/proxy berkredensial tidak pernah bocor.
fn samarkan_kredensial_teks(teks: &str) -> String {
    let mut hasil = String::with_capacity(teks.len());
    let mut sisa = teks;
    loop {
        match sisa.find("://") {
            None => {
                hasil.push_str(sisa);
                break;
            }
            Some(pos) => {
                let sesudah = &sisa[pos + 3..];
                let batas = sesudah
                    .find(|c: char| c.is_whitespace() || c == '/' || c == '"' || c == '\'')
                    .unwrap_or(sesudah.len());
                let otoritas = &sesudah[..batas];
                hasil.push_str(&sisa[..pos + 3]);
                match otoritas.rsplit_once('@') {
                    Some((_, host)) => {
                        hasil.push_str("•••@");
                        hasil.push_str(host);
                    }
                    None => hasil.push_str(otoritas),
                }
                sisa = &sesudah[batas..];
            }
        }
    }
    hasil
}

fn snapshot_unlimited_paths(home: &Path) -> Vec<PathBuf> {
    let mut hasil = vec![
        data_dir(home).join("opencode-unlimited/auth-snapshot/auth.json"),
        data_dir(home).join("opencode/auth-snapshot/auth.json"),
        home.join(".local/share/opencode-unlimited/auth-snapshot/auth.json"),
        config_dir(home).join("auth-snapshot/auth.json"),
        home.join(".config/opencode/auth-snapshot/auth.json"),
        home.join(".opencode/auth-snapshot/auth.json"),
        home.join("AppData/Local/opencode-unlimited/auth-snapshot/auth.json"),
        home.join("AppData/Roaming/opencode-unlimited/auth-snapshot/auth.json"),
        home.join("AppData/Local/opencode/auth-snapshot/auth.json"),
    ];
    hasil.sort();
    hasil.dedup();
    hasil.into_iter().filter(|p| p.is_file()).collect()
}

fn baca_json_map(path: &Path) -> Map<String, Value> {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&strip_jsonc(&t)).ok())
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default()
}

fn samarkan_proxy(url: &str) -> String {
    let u = url.trim();
    if u.is_empty() {
        return String::new();
    }
    // buang kredensial user:pass@ bila ada
    let tanpa_kredensial = match u.split_once("://") {
        Some((skema, sisa)) => match sisa.rsplit_once('@') {
            Some((_, host)) => format!("{skema}://{host}"),
            None => u.to_string(),
        },
        None => u.to_string(),
    };
    tanpa_kredensial
}

fn proses_hidup(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(windows)]
    {
        // CommandLine proses lewat CIM; hanya watcher Unlimited
        // yang diakui, proses lain tidak pernah dihentikan.
        let skrip = format!(
            "(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"
        );
        if let Ok(out) = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &skrip])
            .output()
        {
            let teks = String::from_utf8_lossy(&out.stdout).to_lowercase();
            return teks.contains("unlimited") || teks.contains("proxy-bridge");
        }
        return false;
    }
    #[allow(unreachable_code)]
    let cmdline = format!("/proc/{pid}/cmdline");
    match std::fs::read(&cmdline) {
        Ok(b) => {
            let teks = String::from_utf8_lossy(&b).to_lowercase();
            teks.contains("unlimited") || teks.contains("proxy-bridge")
        }
        Err(_) => false,
    }
}

pub fn deteksi_unlimited(home: &Path, cfg: &Value) -> InfoUnlimited {
    let dir = config_dir(home);
    let mut plugin_terdaftar = false;
    for kunci in ["plugin", "plugins"] {
        match cfg.get(kunci) {
            Some(Value::Array(a)) => {
                if a.iter().any(|v| {
                    v.as_str()
                        .map(|t| t.to_lowercase().contains("unlimited-shield"))
                        .unwrap_or(false)
                }) {
                    plugin_terdaftar = true;
                }
            }
            Some(Value::String(t)) if t.to_lowercase().contains("unlimited-shield") => {
                plugin_terdaftar = true;
            }
            _ => {}
        }
    }
    let plugin_berkas = dir.join("plugins/unlimited-shield/index.js").is_file()
        || dir.join("plugins/unlimited-shield.js").is_file()
        || dir.join("unlimited-shield.state.json").is_file();
    let identity = dir.join("identity.json").is_file()
        || dir.join("unlimited-identity.json").is_file()
        || home.join(".opencode/identity.json").is_file()
        // Windows: shim machine-guid Unlimited
        || home
            .join("AppData/Local/opencode-unlimited/shim/machine-guid.txt")
            .is_file()
        || home
            .join("AppData/Local/opencode-unlimited/identity.json")
            .is_file();
    let snapshots = snapshot_unlimited_paths(home);
    let mut snapshot_providers: Vec<String> = Vec::new();
    for snap in &snapshots {
        for k in baca_json_map(snap).keys() {
            if !snapshot_providers.contains(k) {
                snapshot_providers.push(k.clone());
            }
        }
    }
    snapshot_providers.sort();
    let binary = cari_binary_unlimited(home)
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    // watcher/bridge: pid file + proses hidup, atau autostart
    let mut watcher = false;
    if let Ok(teks) = std::fs::read_to_string(dir.join("unlimited-bridge.pid")) {
        if let Ok(pid) = teks.trim().parse::<u32>() {
            watcher = proses_hidup(pid);
        }
    }
    if !watcher {
        for folder in [
            home.join(".config/autostart"),
            home.join(".config/systemd/user"),
            home.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup"),
        ] {
            if let Ok(entri) = std::fs::read_dir(&folder) {
                for e in entri.flatten() {
                    let nama = e.file_name().to_string_lossy().to_lowercase();
                    if nama.contains("unlimited") {
                        watcher = true;
                    }
                }
            }
        }
    }
    // proxy: state unlimited.json, lalu env proses/shell
    let mut proxy = String::new();
    let state = baca_json_map(&dir.join("unlimited.json"));
    if let Some(p) = state.get("proxy").and_then(|v| v.as_str()) {
        if !p.trim().is_empty() {
            proxy = samarkan_proxy(p);
        }
    }
    if proxy.is_empty() {
        for nama in ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY", "https_proxy", "http_proxy", "all_proxy"] {
            if let Ok(v) = std::env::var(nama) {
                if !v.trim().is_empty() {
                    proxy = samarkan_proxy(&v);
                    break;
                }
            }
        }
    }
    #[cfg(windows)]
    if proxy.is_empty() {
        for (nama, nilai) in env_registry() {
            if ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"].contains(&nama.as_str())
                && !nilai.trim().is_empty()
            {
                proxy = samarkan_proxy(&nilai);
                break;
            }
        }
    }
    if proxy.is_empty() {
        for berkas in [".bashrc", ".profile"] {
            if let Ok(teks) = std::fs::read_to_string(home.join(berkas)) {
                for baris in teks.lines() {
                    if let Some((nama, nilai)) = parse_baris_env(baris) {
                        if ["HTTPS_PROXY", "HTTP_PROXY", "ALL_PROXY"].contains(&nama.as_str())
                            && !nilai.trim().is_empty()
                        {
                            proxy = samarkan_proxy(&nilai);
                        }
                    }
                }
            }
        }
    }
    let terdeteksi = plugin_terdaftar
        || plugin_berkas
        || identity
        || !snapshots.is_empty()
        || !binary.is_empty()
        || watcher
        || dir.join("unlimited.json").is_file();
    let peringatan = if terdeteksi {
        let mut bagian: Vec<String> = Vec::new();
        if plugin_terdaftar || plugin_berkas {
            bagian.push("shield plugin terpasang".into());
        }
        if identity {
            bagian.push("identity/device id virtual ada".into());
        }
        if !snapshots.is_empty() {
            bagian.push(format!(
                "snapshot auth.json ada{} — snapshot lama bisa mengembalikan API key lama sesudah diganti",
                if snapshot_providers.is_empty() {
                    String::new()
                } else {
                    format!(" (provider: {})", snapshot_providers.join(", "))
                }
            ));
        }
        if watcher {
            bagian.push("watcher/bridge/autostart terdeteksi".into());
        }
        if !proxy.is_empty() {
            bagian.push(format!("proxy aktif {proxy}"));
        }
        format!(
            "OpenCode-Unlimited terdeteksi: {}. Saat Terapkan/Cabut, snapshot untuk provider target diperbarui/dibersihkan supaya key lama tidak dipulihkan. Bila masih mengganggu, tekan “Nonaktifkan Unlimited sementara” — Node.js dicari otomatis di semua lokasi umum (nvm/volta/fnm/mise/asdf/sistem) untuk cara resmi opencode-unlimited off, dan bila Node tidak ada aplikasi menonaktifkannya sendiri secara native; data tidak dihapus.",
            bagian.join("; ")
        )
    } else {
        String::new()
    };
    InfoUnlimited {
        terdeteksi,
        plugin_terdaftar,
        plugin_berkas,
        identity,
        snapshot: !snapshots.is_empty(),
        snapshot_providers,
        binary,
        watcher,
        proxy,
        peringatan,
    }
}

/// Netralkan snapshot auth Unlimited untuk provider target: entri
/// diperbarui ke key baru (Terapkan) atau dihapus (Cabut), snapshot
/// dicadangkan dulu, provider lain di snapshot utuh.
pub fn netralkan_snapshot_unlimited(
    home: &Path,
    provider_id: &str,
    key_baru: Option<&str>,
) -> (String, bool) {
    let mut laporan: Vec<String> = Vec::new();
    let mut ok = true;
    for snap in snapshot_unlimited_paths(home) {
        let mut map = baca_json_map(&snap);
        if !map.contains_key(provider_id) {
            continue;
        }
        let cadangan_snap = cadangan(&snap);
        match key_baru {
            Some(key) if !key.trim().is_empty() => {
                map.insert(
                    provider_id.to_string(),
                    json!({"type": "api", "key": key.trim()}),
                );
            }
            _ => {
                map.remove(provider_id);
            }
        }
        let isi = serde_json::to_string_pretty(&Value::Object(map)).unwrap_or_default() + "\n";
        match tulis_0600(&snap, &isi) {
            Ok(()) => laporan.push(format!(
                "Snapshot auth OpenCode-Unlimited sudah {} untuk provider {provider_id}, jadi key lama tidak akan dipulihkan{}",
                if key_baru.map(|k| !k.trim().is_empty()).unwrap_or(false) {
                    "diperbarui ke key baru"
                } else {
                    "dibersihkan"
                },
                if cadangan_snap.is_empty() {
                    ".".to_string()
                } else {
                    format!(" (cadangan {cadangan_snap}).")
                }
            )),
            Err(e) => {
                ok = false;
                laporan.push(format!(
                    "Peringatan: snapshot auth OpenCode-Unlimited di {} gagal diperbarui ({e}). Snapshot lama itu bisa mengembalikan key lama; nonaktifkan Unlimited sementara atau hapus snapshot itu manual.",
                    snap.display()
                ));
            }
        }
    }
    (laporan.join("\n"), ok)
}

/// Entri plugin ini menunjuk unlimited-shield? Bentuk string,
/// pasangan [nama, opsi], atau objek bernama.
fn entri_plugin_unlimited(v: &Value) -> bool {
    match v {
        Value::String(t) => t.to_lowercase().contains("unlimited-shield"),
        Value::Array(a) => a.first().map(entri_plugin_unlimited).unwrap_or(false),
        Value::Object(map) => ["name", "plugin", "id", "path"].iter().any(|k| {
            map.get(*k)
                .and_then(|x| x.as_str())
                .map(|t| t.to_lowercase().contains("unlimited-shield"))
                .unwrap_or(false)
        }),
        _ => false,
    }
}

/// Cari binary opencode untuk mengosongkan proxy service env:
/// PATH yang diberikan, lokasi HOME umum, lalu lokasi sistem.
fn cari_binary_opencode(home: &Path, path_env: Option<&str>, sistem: &Path) -> Option<PathBuf> {
    let dari_path = |teks: &str| -> Option<PathBuf> {
        for dir in std::env::split_paths(teks) {
            for calon in kandidat_binary(&dir, "opencode") {
                if executable(&calon) {
                    return Some(calon);
                }
            }
        }
        None
    };
    if let Some(p) = path_env {
        if let Some(b) = dari_path(p) {
            return Some(b);
        }
    } else if let Ok(p) = std::env::var("PATH") {
        if let Some(b) = dari_path(&p) {
            return Some(b);
        }
    }
    for folder in [
        home.join(".local/bin"),
        home.join("bin"),
        home.join(".opencode/bin"),
        // Windows: shim npm global, scoop, pemasangan resmi
        home.join("AppData/Roaming/npm"),
        home.join("scoop/shims"),
        home.join("AppData/Local/Programs/opencode"),
        sistem.join("usr/local/bin"),
        sistem.join("usr/bin"),
    ] {
        for calon in kandidat_binary(&folder, "opencode") {
            if executable(&calon) {
                return Some(calon);
            }
        }
    }
    None
}

/// Kirim SIGTERM hanya ke proses yang cmdline-nya benar watcher/
/// bridge Unlimited. Mengembalikan true bila sinyal terkirim.
fn hentikan_watcher(pid: u32) -> bool {
    if !proses_hidup(pid) {
        return false;
    }
    #[cfg(windows)]
    {
        return Command::new("taskkill")
            .args(["/PID", &pid.to_string(), "/T"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
    }
    #[allow(unreachable_code)]
    for kill in ["kill", "/bin/kill", "/usr/bin/kill"] {
        if Command::new(kill)
            .arg("-TERM")
            .arg(pid.to_string())
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            return true;
        }
    }
    false
}

/// Fallback native TANPA Node: meniru perilaku resmi
/// `opencode-unlimited off` (watcher berhenti, plugin dilepas dari
/// daftar, koneksi langsung lagi) langsung dari Rust. Data, sesi,
/// dan identity Unlimited tidak dihapus.
pub fn nonaktifkan_unlimited_native(
    home: &Path,
    alasan: &str,
    path_env: Option<&str>,
    sistem: &Path,
) -> HasilTerapkan {
    let mut dilakukan: Vec<String> = Vec::new();
    let mut peringatan: Vec<String> = Vec::new();
    let mut ok = true;

    // 1. Lepas plugin unlimited-shield dari config global (cadangan
    // dulu; entri plugin lain dan isi config lain utuh).
    let (config_path, config_ada) = cari_config(home);
    if config_ada {
        match baca_config(&config_path) {
            Ok(mut cfg) => {
                let mut berubah = false;
                if let Some(obj) = cfg.as_object_mut() {
                    for kunci in ["plugin", "plugins"] {
                        match obj.get(kunci).cloned() {
                            Some(Value::Array(a)) => {
                                let sisa: Vec<Value> = a
                                    .into_iter()
                                    .filter(|v| !entri_plugin_unlimited(v))
                                    .collect();
                                if sisa.len()
                                    != obj
                                        .get(kunci)
                                        .and_then(|v| v.as_array())
                                        .map(|x| x.len())
                                        .unwrap_or(0)
                                {
                                    berubah = true;
                                    if sisa.is_empty() {
                                        obj.remove(kunci);
                                    } else {
                                        obj.insert(kunci.to_string(), Value::Array(sisa));
                                    }
                                }
                            }
                            Some(Value::String(t))
                                if t.to_lowercase().contains("unlimited-shield") =>
                            {
                                obj.remove(kunci);
                                berubah = true;
                            }
                            _ => {}
                        }
                    }
                }
                if berubah {
                    let cadangan_cfg = cadangan(&config_path);
                    let isi =
                        serde_json::to_string_pretty(&cfg).unwrap_or_default() + "\n";
                    match std::fs::write(&config_path, isi) {
                        Ok(()) => dilakukan.push(format!(
                            "Plugin unlimited-shield dilepas dari daftar plugin di {}{}; entri plugin lain dan isi config lain utuh.",
                            config_path.display(),
                            if cadangan_cfg.is_empty() {
                                String::new()
                            } else {
                                format!(" (cadangan {cadangan_cfg})")
                            }
                        )),
                        Err(e) => {
                            ok = false;
                            peringatan.push(format!(
                                "Plugin unlimited-shield gagal dilepas dari {} ({e}).",
                                config_path.display()
                            ));
                        }
                    }
                } else {
                    dilakukan.push(
                        "Plugin unlimited-shield tidak terdaftar di config OpenCode (sudah bersih)."
                            .into(),
                    );
                }
            }
            Err(e) => {
                ok = false;
                peringatan.push(format!(
                    "Config OpenCode tidak bisa dibaca, plugin belum dilepas: {}",
                    samarkan_kredensial_teks(&e)
                ));
            }
        }
    } else {
        dilakukan.push(
            "Config OpenCode belum ada, tidak ada plugin yang perlu dilepas.".into(),
        );
    }

    // 2. Hentikan watcher/bridge lewat berkas pid — hanya bila
    // cmdline prosesnya benar mengandung unlimited/proxy-bridge.
    let mut pid_paths = vec![
        config_dir(home).join("unlimited-bridge.pid"),
        home.join(".config/opencode/unlimited-bridge.pid"),
        home.join(".opencode/unlimited-bridge.pid"),
    ];
    pid_paths.sort();
    pid_paths.dedup();
    let mut watcher_ditangani = false;
    for pid_path in &pid_paths {
        if !pid_path.is_file() {
            continue;
        }
        watcher_ditangani = true;
        let pid = std::fs::read_to_string(pid_path)
            .ok()
            .and_then(|t| t.trim().parse::<u32>().ok());
        match pid {
            Some(pid) if proses_hidup(pid) => {
                if hentikan_watcher(pid) {
                    dilakukan.push(format!(
                        "Watcher/bridge Unlimited (pid {pid}) dihentikan."
                    ));
                } else {
                    peringatan.push(format!(
                        "Watcher/bridge Unlimited (pid {pid}) terdeteksi tetapi gagal dihentikan; tutup proses itu manual bila masih mengganggu."
                    ));
                }
            }
            Some(pid) => {
                // Prosesnya bukan watcher Unlimited (atau sudah mati):
                // jangan bunuh proses lain, cukup bersihkan pid basi.
                dilakukan.push(format!(
                    "Berkas pid watcher dibersihkan; proses pid {pid} bukan watcher Unlimited jadi tidak dihentikan."
                ));
            }
            None => {
                dilakukan.push("Berkas pid watcher basi dibersihkan.".into());
            }
        }
        let _ = std::fs::remove_file(pid_path);
    }
    if !watcher_ditangani {
        dilakukan.push("Watcher/bridge Unlimited tidak terdeteksi berjalan.".into());
    }

    // 3. Nonaktifkan autostart (ganti nama jadi .disabled, jangan
    // hapus); unit systemd user hanya dilaporkan, tidak dihapus.
    let autostart = if di_windows() {
        home.join("AppData/Roaming/Microsoft/Windows/Start Menu/Programs/Startup")
    } else {
        home.join(".config/autostart")
    };
    let mut autostart_dimatikan: Vec<String> = Vec::new();
    if let Ok(entri) = std::fs::read_dir(&autostart) {
        let mut berkas: Vec<PathBuf> = entri.flatten().map(|e| e.path()).collect();
        berkas.sort();
        for path in berkas {
            let nama = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            if !nama.to_lowercase().contains("unlimited")
                || nama.to_lowercase().ends_with(".disabled")
            {
                continue;
            }
            let mut tujuan = autostart.join(format!("{nama}.disabled"));
            let mut n = 1;
            while tujuan.exists() {
                tujuan = autostart.join(format!("{nama}.disabled-{n}"));
                n += 1;
            }
            match std::fs::rename(&path, &tujuan) {
                Ok(()) => autostart_dimatikan.push(nama),
                Err(e) => peringatan.push(format!(
                    "Autostart {nama} gagal dinonaktifkan ({e})."
                )),
            }
        }
    }
    if !autostart_dimatikan.is_empty() {
        dilakukan.push(format!(
            "Autostart Unlimited dinonaktifkan (diganti nama jadi .disabled, tidak dihapus): {}.",
            autostart_dimatikan.join(", ")
        ));
    }
    #[cfg(windows)]
    {
        // Autostart registry HKCU Run: hapus hanya nilai yang
        // namanya/data-nya menyebut unlimited.
        if let Ok(out) = Command::new("reg")
            .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run"])
            .output()
        {
            for (nama, nilai) in parse_reg_query(&String::from_utf8_lossy(&out.stdout)) {
                if nama.to_lowercase().contains("unlimited")
                    || nilai.to_lowercase().contains("opencode-unlimited")
                {
                    let _ = Command::new("reg")
                        .args([
                            "delete",
                            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
                            "/v",
                            &nama,
                            "/f",
                        ])
                        .output();
                    dilakukan.push(format!(
                        "Autostart registry Unlimited ({nama}) dimatikan; nilai autostart lain utuh."
                    ));
                }
            }
        }
    }
    let systemd_user = home.join(".config/systemd/user");
    let mut unit_unlimited: Vec<String> = Vec::new();
    if let Ok(entri) = std::fs::read_dir(&systemd_user) {
        for e in entri.flatten() {
            let nama = e.file_name().to_string_lossy().to_string();
            if nama.to_lowercase().contains("unlimited") {
                unit_unlimited.push(nama);
            }
        }
    }
    unit_unlimited.sort();
    if !unit_unlimited.is_empty() {
        peringatan.push(format!(
            "Unit systemd user Unlimited ditemukan dan tidak dihapus: {}. Bila watcher masih menyala sesudah masuk ulang, nonaktifkan dengan: systemctl --user disable {}",
            unit_unlimited.join(", "),
            unit_unlimited.join(" ")
        ));
    }

    // 4. Koneksi langsung lagi: kosongkan proxy di service env
    // OpenCode lewat mekanisme yang sama dengan API key
    // (`opencode service set env NAMA ""`). Kegagalan di sini
    // peringatan saja, tidak menggagalkan seluruhnya. Nilai proxy
    // tidak pernah ditampilkan.
    match cari_binary_opencode(home, path_env, sistem) {
        Some(opencode) => {
            let path_anak = path_anak_proses(None, Some(&opencode), path_env);
            let mut gagal: Vec<String> = Vec::new();
            for nama in [
                "HTTPS_PROXY",
                "HTTP_PROXY",
                "ALL_PROXY",
                "https_proxy",
                "http_proxy",
                "all_proxy",
            ] {
                let hasil = Command::new(&opencode)
                    .args(["service", "set", "env", nama, ""])
                    .env("HOME", home)
            .env("USERPROFILE", home)
                    .env("PATH", &path_anak)
                    .output();
                if !hasil.map(|o| o.status.success()).unwrap_or(false) {
                    gagal.push(nama.to_string());
                }
            }
            if gagal.is_empty() {
                dilakukan.push(
                    "Proxy di service env OpenCode dikosongkan, koneksi langsung lagi.".into(),
                );
            } else {
                peringatan.push(format!(
                    "Proxy service env belum berhasil dikosongkan untuk: {}. Koneksi mungkin masih lewat proxy Unlimited; kosongkan manual lewat opencode service set env.",
                    gagal.join(", ")
                ));
            }
        }
        None => {
            peringatan.push(
                "Binary opencode tidak ditemukan, jadi proxy di service env belum dikosongkan. Bila koneksi masih lewat proxy Unlimited, kosongkan HTTPS_PROXY/HTTP_PROXY/ALL_PROXY di service env OpenCode."
                    .into(),
            );
        }
    }

    let mut rincian = dilakukan;
    for p in &peringatan {
        rincian.push(format!("Peringatan: {p}"));
    }
    HasilTerapkan {
        ok,
        pesan: format!(
            "OpenCode-Unlimited dinonaktifkan sementara dengan fallback native aplikasi ({alasan}): watcher berhenti, plugin dilepas dari config, autostart dimatikan, koneksi langsung lagi. Data, sesi, dan identity tidak dihapus. Nyalakan lagi kapan pun dengan opencode-unlimited on."
        ),
        unlimited: rincian.join("\n"),
        unlimited_ok: ok,
        key_tersimpan_ok: true,
        ..Default::default()
    }
}

/// Nonaktifkan Unlimited: cara resmi `opencode-unlimited off`
/// dengan Node yang dicari di semua lokasi umum dan foldernya
/// disuntikkan ke PATH anak proses; fallback native bila Node
/// tidak ada di mana pun atau `off` gagal karena node tidak
/// ditemukan. `path_env`/`sistem` bisa disuntik untuk tes.
pub fn nonaktifkan_unlimited_dengan(
    home: &Path,
    path_env: Option<&str>,
    sistem: &Path,
) -> Result<HasilTerapkan, String> {
    let node = cari_node_di(home, path_env, sistem);
    let binary = cari_binary_unlimited(home);
    let Some(binary) = binary else {
        return Ok(nonaktifkan_unlimited_native(
            home,
            "perintah opencode-unlimited tidak ditemukan, jadi aplikasi menonaktifkannya sendiri",
            path_env,
            sistem,
        ));
    };
    if node.is_none() && binary_butuh_node(&binary) {
        return Ok(nonaktifkan_unlimited_native(
            home,
            "Node.js tidak ditemukan di PATH, nvm, volta, fnm, mise, asdf, maupun lokasi sistem — kamu tidak perlu memasang Node manual",
            path_env,
            sistem,
        ));
    }
    let path_anak = path_anak_proses(node.as_deref(), Some(&binary), path_env);
    let hasil = Command::new(&binary)
        .arg("off")
        .env("HOME", home)
            .env("USERPROFILE", home)
        .env("PATH", &path_anak)
        .output();
    let out = match hasil {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            // Interpreter shebang (node) tidak ditemukan kernel.
            return Ok(nonaktifkan_unlimited_native(
                home,
                "perintah resmi gagal jalan karena Node.js tidak ditemukan",
                path_env,
                sistem,
            ));
        }
        Err(e) => {
            return Ok(HasilTerapkan {
                ok: false,
                pesan: format!(
                    "Tidak bisa menjalankan opencode-unlimited off: {}",
                    samarkan_kredensial_teks(&e.to_string())
                ),
                unlimited_ok: false,
                key_tersimpan_ok: true,
                ..Default::default()
            });
        }
    };
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        let cara_node = match &node {
            Some(n) => format!(
                " Node.js ditemukan di {} dan foldernya disuntikkan ke PATH perintah resmi, jadi tetap jalan walau aplikasi dibuka dari menu.",
                n.display()
            ),
            None => String::new(),
        };
        Ok(HasilTerapkan {
            ok: true,
            pesan: format!(
                "OpenCode-Unlimited dinonaktifkan sementara dengan cara resminya (opencode-unlimited off): watcher berhenti, plugin dilepas dari config, proxy langsung. Data, sesi, dan identity tidak dihapus. Nyalakan lagi kapan pun dengan opencode-unlimited on.{cara_node}"
            ),
            unlimited: samarkan_kredensial_teks(&stdout),
            unlimited_ok: true,
            key_tersimpan_ok: true,
            ..Default::default()
        })
    } else if gagal_karena_node(&stderr) || gagal_karena_node(&stdout) {
        Ok(nonaktifkan_unlimited_native(
            home,
            "perintah resmi opencode-unlimited off gagal karena Node.js tidak ditemukan",
            path_env,
            sistem,
        ))
    } else {
        Ok(HasilTerapkan {
            ok: false,
            pesan: format!(
                "opencode-unlimited off gagal{}. Coba jalankan manual di terminal: opencode-unlimited off",
                if stderr.is_empty() {
                    String::new()
                } else {
                    format!(" ({})", samarkan_kredensial_teks(&stderr))
                }
            ),
            unlimited: samarkan_kredensial_teks(&stdout),
            unlimited_ok: false,
            key_tersimpan_ok: true,
            ..Default::default()
        })
    }
}

pub fn nonaktifkan_unlimited_di(home: &Path) -> Result<HasilTerapkan, String> {
    nonaktifkan_unlimited_dengan(home, None, &akar_sistem())
}


fn berkas_riwayat(home: &Path) -> PathBuf {
    home.join(".config/pengatur-opencode/riwayat.json")
}
pub fn baca_riwayat(home: &Path) -> Vec<Riwayat> {
    std::fs::read_to_string(berkas_riwayat(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}
fn catat_riwayat(home: &Path, aksi: &str, provider: &str, pesan: &str, cadangan: &str) {
    let mut daftar = baca_riwayat(home);
    daftar.insert(0, Riwayat {
        waktu: SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        aksi: aksi.to_string(),
        provider: provider.to_string(),
        pesan: pesan.to_string(),
        cadangan: cadangan.to_string(),
    });
    daftar.truncate(20);
    let path = berkas_riwayat(home);
    if let Some(dir) = path.parent() { let _ = std::fs::create_dir_all(dir); }
    if let Ok(isi) = serde_json::to_string_pretty(&daftar) {
        let _ = std::fs::write(&path, isi + "\n");
    }
}

// ---------- deteksi ----------

pub fn deteksi_di(home: &Path) -> HasilDeteksi {
    let (config_path, ada) = cari_config(home);
    let cfg = baca_config(&config_path).unwrap_or_else(|_| json!({}));
    let mut project = String::new();
    if let Ok(cwd) = std::env::current_dir() {
        for nama in ["opencode.json", "opencode.jsonc"] {
            let p = cwd.join(nama);
            if p.is_file() && p != config_path {
                project = p.display().to_string();
                break;
            }
        }
    }
    let (oc_ada, oc_versi) = versi_opencode();
    let mut kredensial_tersimpan = kredensial_dari_auth_json(home);
    if oc_ada {
        if let Ok(daftar) = auth_list(home, Path::new(&nama_binary("opencode"))) {
            for k in daftar {
                if !kredensial_tersimpan
                    .iter()
                    .any(|x| x.provider == k.provider && x.sumber == k.sumber && x.label == k.label)
                {
                    kredensial_tersimpan.push(k);
                }
            }
        }
    }
    let node = cari_node(home);
    HasilDeteksi {
        home: home.display().to_string(),
        config_path: config_path.display().to_string(),
        config_ada: ada,
        format: format_dari(&cfg).to_string(),
        project_config: project,
        providers: providers_dari(&cfg),
        envs: pindai_env(home),
        kredensial_tersimpan,
        opencode_ada: oc_ada,
        opencode_versi: oc_versi,
        model_default: cfg
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        model_kecil: cfg
            .get("small_model")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string(),
        node_ada: node.is_some(),
        node_path: node.map(|p| p.display().to_string()).unwrap_or_default(),
        unlimited: deteksi_unlimited(home, &cfg),
        riwayat: baca_riwayat(home),
    }
}

// ---------- preset kustom pribadi ----------

fn berkas_preset(home: &Path) -> PathBuf {
    home.join(".config")
        .join("pengatur-opencode")
        .join("preset-kustom.json")
}

pub fn baca_preset_kustom(home: &Path) -> Vec<PresetKustom> {
    std::fs::read_to_string(berkas_preset(home))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

pub fn simpan_preset_kustom(home: &Path, preset: PresetKustom) -> Result<Vec<PresetKustom>, String> {
    let id = sanitasi_id(&preset.id);
    if id.is_empty() || preset.nama.trim().is_empty() || preset.base.trim().is_empty() {
        return Err("Nama, ID, dan base URL provider kustom wajib diisi.".into());
    }
    let mut daftar = baca_preset_kustom(home);
    let baru = PresetKustom {
        id: id.clone(),
        nama: preset.nama.trim().to_string(),
        base: preset.base.trim().trim_end_matches('/').to_string(),
        env: if preset.env.trim().is_empty() {
            format!("{}_API_KEY", id.to_uppercase().replace('-', "_"))
        } else {
            preset.env.trim().to_string()
        },
        petunjuk: preset.petunjuk.trim().to_string(),
        mode_kompatibel: preset.mode_kompatibel,
    };
    if let Some(p) = daftar.iter_mut().find(|p| p.id == id) {
        *p = baru;
    } else {
        daftar.push(baru);
    }
    let path = berkas_preset(home);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&daftar).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(daftar)
}

pub fn hapus_preset_kustom(home: &Path, id: &str) -> Result<Vec<PresetKustom>, String> {
    let mut daftar = baca_preset_kustom(home);
    daftar.retain(|p| p.id != id);
    let path = berkas_preset(home);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&daftar).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    Ok(daftar)
}

pub fn sanitasi_id(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .to_string()
}

// ---------- ambil model & uji chat ----------

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .build()
}

fn pesan_http(status: u16, konteks: &str) -> String {
    match status {
        401 | 403 => format!("{konteks}: API key ditolak (HTTP {status}). Periksa key-nya, mungkin salah salin atau sudah dicabut."),
        404 => format!("{konteks}: endpoint tidak ditemukan (HTTP 404). Periksa base URL-nya, biasanya berakhiran /v1 dan jangan ditambah /chat/completions."),
        429 => format!("{konteks}: kuota/rate limit habis (HTTP 429). Coba lagi nanti atau periksa saldo provider."),
        s => format!("{konteks}: server menjawab HTTP {s}."),
    }
}

pub fn ambil_model(base_url: &str, api_key: &str) -> Result<Vec<ModelInfo>, String> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err("Base URL masih kosong.".into());
    }
    let url = format!("{base}/models");
    let mut req = agent().get(&url);
    if !api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", api_key.trim()));
    }
    let resp = match req.call() {
        Ok(r) => r,
        Err(ureq::Error::Status(code, _)) => return Err(pesan_http(code, "Ambil model gagal")),
        Err(e) => {
            return Err(format!(
                "Tidak bisa menghubungi {base} ({e}). Periksa koneksi internet, atau untuk provider lokal pastikan layanannya menyala."
            ))
        }
    };
    let v: Value = resp
        .into_json()
        .map_err(|e| format!("Jawaban daftar model tidak terbaca: {e}"))?;
    let arr = v
        .get("data")
        .and_then(|d| d.as_array())
        .cloned()
        .unwrap_or_default();
    let mut hasil: Vec<ModelInfo> = arr
        .iter()
        .filter_map(|m| {
            let id = m.get("id").and_then(|x| x.as_str())?.to_string();
            let nama = m
                .get("name")
                .and_then(|x| x.as_str())
                .unwrap_or(&id)
                .to_string();
            let context = m
                .get("context_length")
                .or_else(|| m.get("context_window"))
                .or_else(|| m.get("limit").and_then(|l| l.get("context")))
                .and_then(|x| x.as_u64());
            let output = m
                .get("max_output_tokens")
                .or_else(|| m.get("limit").and_then(|l| l.get("output")))
                .and_then(|x| x.as_u64());
            Some(ModelInfo {
                id,
                nama,
                context,
                output,
            })
        })
        .collect();
    hasil.sort_by(|a, b| a.id.cmp(&b.id));
    if hasil.is_empty() {
        return Err(
            "Endpoint menjawab, tapi daftar modelnya kosong. Tambahkan model manual di bawah."
                .into(),
        );
    }
    Ok(hasil)
}

enum HasilUjiSatu {
    Berhasil(String),
    KontrolDitolak(String),
    Gagal(String),
}

fn satu_uji_chat(base_url: &str, api_key: &str, model: &str, dengan_kontrol: bool) -> HasilUjiSatu {
    let base = base_url.trim().trim_end_matches('/');
    let url = format!("{base}/chat/completions");
    let mut req = agent().post(&url).set("Content-Type", "application/json");
    if !api_key.trim().is_empty() {
        req = req.set("Authorization", &format!("Bearer {}", api_key.trim()));
    }
    let mut body = json!({
        "model": model,
        "messages": [{"role": "user", "content": "Balas singkat: OK"}],
        "max_tokens": 16
    });
    if dengan_kontrol {
        // Meniru kontrol yang dikirim OpenCode saat variant reasoning
        // dipilih (variant otomatis low/medium/high di OpenCode 2).
        body["reasoning_effort"] = json!("medium");
    }
    let (status, v) = match req.send_json(body) {
        Ok(resp) => {
            let status = resp.status();
            (status, resp.into_json().unwrap_or(json!({})))
        }
        Err(ureq::Error::Status(code, resp)) => {
            let v: Value = resp.into_json().unwrap_or(json!({}));
            (code, v)
        }
        Err(e) => {
            return HasilUjiSatu::Gagal(format!(
                "Uji chat tidak tersambung ({e}). Konfigurasi tetap sudah diterapkan."
            ))
        }
    };
    let err_teks = v
        .get("error")
        .map(|e| {
            e.get("message")
                .and_then(|m| m.as_str())
                .map(|m| m.to_string())
                .unwrap_or_else(|| e.to_string())
        })
        .unwrap_or_default();
    let gabungan = format!("{} {}", err_teks, v).to_lowercase();
    let kontrol_ditolak = gabungan.contains("requested control is not supported")
        || gabungan.contains("control is not supported")
        || (gabungan.contains("reasoning_effort")
            && (gabungan.contains("not supported")
                || gabungan.contains("unsupported")
                || gabungan.contains("unknown")
                || gabungan.contains("invalid")));
    if kontrol_ditolak {
        return HasilUjiSatu::KontrolDitolak(err_teks);
    }
    if status >= 400 {
        let mut pesan = pesan_http(status, "Uji chat gagal");
        if !err_teks.is_empty() {
            pesan.push_str(&format!(" Pesan provider: {err_teks}"));
        }
        return HasilUjiSatu::Gagal(pesan);
    }
    if !err_teks.is_empty() {
        return HasilUjiSatu::Gagal(format!("Uji chat: provider menjawab error — {err_teks}"));
    }
    let teks = v
        .pointer("/choices/0/message/content")
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if teks.is_empty() {
        HasilUjiSatu::Berhasil("Uji chat: tersambung, tapi balasan kosong.".into())
    } else {
        let pendek: String = teks.chars().take(80).collect();
        HasilUjiSatu::Berhasil(format!("Uji chat berhasil, model membalas: “{pendek}”"))
    }
}

/// Uji chat meniru OpenCode: pertama kirim dengan kontrol reasoning
/// (reasoning_effort) seperti variant OpenCode. Bila model guest menolak
/// kontrol itu, ulangi tanpa kontrol dan laporkan diagnosisnya, supaya
/// penolakan yang dialami pengguna di OpenCode tertangkap di sini juga.
/// Mengembalikan (pesan, diagnosis_kontrol_guest).
pub fn uji_chat_diagnosis(
    base_url: &str,
    api_key: &str,
    model: &str,
    mode_kompatibel: bool,
) -> (String, bool) {
    match satu_uji_chat(base_url, api_key, model, true) {
        HasilUjiSatu::Berhasil(pesan) => (pesan, false),
        HasilUjiSatu::Gagal(pesan) => (pesan, false),
        HasilUjiSatu::KontrolDitolak(err) => {
            let diagnosis = if mode_kompatibel {
                "Diagnosis: model ini menolak kontrol reasoning OpenCode (model guest/gratis). Mode kompatibilitas sudah diterapkan: variant reasoning dimatikan untuk provider ini, jadi OpenCode tidak mengirim kontrol itu lagi. Tutup dan buka lagi OpenCode, lalu pilih modelnya tanpa akhiran #variant."
            } else {
                "Diagnosis: model ini menolak kontrol reasoning OpenCode (model guest/gratis). Aktifkan \"Mode kompatibilitas model guest\" lalu terapkan ulang supaya variant reasoning dimatikan untuk provider ini."
            };
            match satu_uji_chat(base_url, api_key, model, false) {
                HasilUjiSatu::Berhasil(pesan) => (
                    format!(
                        "{pesan} (tanpa kontrol reasoning). {diagnosis}{}",
                        if err.is_empty() {
                            String::new()
                        } else {
                            format!(" Pesan provider: {err}")
                        }
                    ),
                    true,
                ),
                HasilUjiSatu::KontrolDitolak(_) | HasilUjiSatu::Gagal(_) => (
                    format!(
                        "Uji chat dengan kontrol reasoning ditolak provider. {diagnosis}{}",
                        if err.is_empty() {
                            String::new()
                        } else {
                            format!(" Pesan provider: {err}")
                        }
                    ),
                    true,
                ),
            }
        }
    }
}

pub fn uji_chat(base_url: &str, api_key: &str, model: &str) -> String {
    uji_chat_diagnosis(base_url, api_key, model, false).0
}

// ---------- terapkan & cabut ----------

fn entri_provider(req: &PermintaanTerapkan, format: &str, id: &str, mode_kompatibel: bool) -> Value {
    let mut models = Map::new();
    for m in &req.models {
        let mut e = Map::new();
        e.insert(
            "name".into(),
            json!(if m.nama.trim().is_empty() { &m.id } else { &m.nama }),
        );
        if m.context.is_some() || m.output.is_some() {
            let mut limit = Map::new();
            if let Some(c) = m.context {
                limit.insert("context".into(), json!(c));
            }
            if let Some(o) = m.output {
                limit.insert("output".into(), json!(o));
            }
            e.insert("limit".into(), Value::Object(limit));
        }
        if mode_kompatibel && format == "v2" {
            // Matikan variant reasoning otomatis OpenCode 2: tanpa ini
            // OpenCode menambah variant low/medium/high dan memilihnya
            // mengirim reasoning_effort yang ditolak model guest.
            e.insert(
                "capabilities".into(),
                json!({"reasoning": {"supported": false}}),
            );
        }
        // Format V1: sengaja tanpa variants/options reasoning apa pun.
        models.insert(m.id.clone(), Value::Object(e));
    }
    let base = req.base_url.trim().trim_end_matches('/');
    let ada_key = !req.api_key.trim().is_empty();
    if format == "v2" {
        let mut settings = Map::new();
        settings.insert("baseURL".into(), json!(base));
        if ada_key {
            settings.insert(
                "apiKey".into(),
                json!(format!("{{env:{}}}", req.env_name.trim())),
            );
        }
        json!({
            "name": req.nama.trim(),
            "package": "@opencode/ai/providers/openai-compatible",
            "env": if ada_key { json!([req.env_name.trim()]) } else { json!([]) },
            "settings": settings,
            "models": models
        })
    } else {
        let mut options = Map::new();
        options.insert("baseURL".into(), json!(base));
        if ada_key {
            options.insert(
                "apiKey".into(),
                json!(format!("{{env:{}}}", req.env_name.trim())),
            );
        }
        let _ = id;
        json!({
            "name": req.nama.trim(),
            "npm": "@ai-sdk/openai-compatible",
            "options": options,
            "models": models
        })
    }
}

pub fn terapkan_di(home: &Path, req: &PermintaanTerapkan) -> Result<HasilTerapkan, String> {
    let id = sanitasi_id(&req.provider_id);
    if id.is_empty() {
        return Err("ID provider kosong.".into());
    }
    if req.base_url.trim().is_empty() {
        return Err("Base URL kosong.".into());
    }
    if req.models.is_empty() {
        return Err("Pilih minimal satu model dulu.".into());
    }
    let (config_path, _ada) = cari_config(home);
    let mut cfg = baca_config(&config_path)?;
    if !cfg.is_object() {
        cfg = json!({});
    }
    let terdeteksi = format_dari(&cfg);
    let (oc_ada, oc_versi) = versi_opencode();
    let format = if terdeteksi != "baru" {
        terdeteksi.to_string()
    } else if oc_ada && oc_versi.trim_start_matches('v').starts_with('1') {
        "v1".to_string()
    } else {
        "v2".to_string()
    };
    let cadangan_path = cadangan(&config_path);
    let mode_kompatibel = mode_kompatibel_efektif(req);
    // Kontrol lama di entri provider ini (sebelum diganti) + agent-nya.
    let mut kontrol_dibersihkan = 0usize;
    for kunci_lama in ["providers", "provider"] {
        if let Some(lama) = cfg
            .get(kunci_lama)
            .and_then(|m| m.get(&id))
        {
            kontrol_dibersihkan += hitung_kontrol(lama);
        }
    }
    if mode_kompatibel {
        kontrol_dibersihkan += bersihkan_kontrol_agent(&mut cfg, &id);
    }
    let kunci = if format == "v2" { "providers" } else { "provider" };
    let obj = cfg.as_object_mut().unwrap();
    obj.entry("$schema".to_string())
        .or_insert_with(|| json!("https://opencode.ai/config.json"));
    let map = obj
        .entry(kunci.to_string())
        .or_insert_with(|| json!({}));
    if !map.is_object() {
        *map = json!({});
    }
    map.as_object_mut()
        .unwrap()
        .insert(id.clone(), entri_provider(req, &format, &id, mode_kompatibel));
    if !req.model_default.trim().is_empty() {
        obj.insert(
            "model".into(),
            json!(format!("{id}/{}", req.model_default.trim())),
        );
    }
    if !req.model_kecil.trim().is_empty() {
        obj.insert(
            "small_model".into(),
            json!(format!("{id}/{}", req.model_kecil.trim())),
        );
    }
    if let Some(dir) = config_path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Tidak bisa membuat folder konfigurasi: {e}"))?;
    }
    let isi = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())? + "\n";
    std::fs::write(&config_path, isi)
        .map_err(|e| format!("Tidak bisa menulis {}: {e}", config_path.display()))?;

    // env key: ganti lama bersih — registry HKCU di Windows,
    // .bashrc (+.profile bila ada baris lama) di Linux
    let mut key_diganti = false;
    let env_name = req.env_name.trim();
    if !req.api_key.trim().is_empty() && !env_name.is_empty() {
        key_diganti = tulis_env_pengguna(home, env_name, req.api_key.trim())?;
        // layanan latar OpenCode 2
        if oc_ada && format == "v2" {
            let _ = Command::new(nama_binary("opencode"))
                .args(["service", "set", "env", env_name, req.api_key.trim()])
                .output();
        }
    }

    let binary_oc = if oc_ada {
        Some(PathBuf::from(nama_binary("opencode")))
    } else {
        None
    };
    let (key_tersimpan, key_tersimpan_ok) = bersihkan_kredensial_tersimpan(
        home,
        &id,
        if req.api_key.trim().is_empty() {
            None
        } else {
            Some(req.api_key.trim())
        },
        &format,
        binary_oc.as_deref(),
    );
    let (unlimited, unlimited_ok) = netralkan_snapshot_unlimited(
        home,
        &id,
        if req.api_key.trim().is_empty() {
            None
        } else {
            Some(req.api_key.trim())
        },
    );
    let (uji, diagnosis_kontrol) = if req.uji_chat {
        let model = if !req.model_default.trim().is_empty() {
            req.model_default.trim()
        } else {
            &req.models[0].id
        };
        uji_chat_diagnosis(&req.base_url, &req.api_key, model, mode_kompatibel)
    } else {
        (String::new(), false)
    };

    catat_riwayat(home, "Terapkan", &id, &format!("{} model diterapkan", req.models.len()), &cadangan_path);
    Ok(HasilTerapkan {
        ok: true,
        pesan: format!(
            "Provider {} sudah diterapkan ke OpenCode ({} model). Buka terminal baru (di Windows: jendela PowerShell/CMD baru supaya env registry terbaca) lalu jalankan opencode, ketik /models untuk memilih.",
            req.nama.trim(),
            req.models.len()
        ),
        config_path: config_path.display().to_string(),
        cadangan: cadangan_path,
        format,
        key_diganti,
        uji,
        mode_kompatibel,
        kontrol_dibersihkan,
        diagnosis_kontrol,
        key_tersimpan,
        key_tersimpan_ok,
        unlimited,
        unlimited_ok,
    })
}

pub fn cabut_di(home: &Path, provider_id: &str, env_name: &str) -> Result<HasilTerapkan, String> {
    let (config_path, ada) = cari_config(home);
    if !ada {
        return Err("Konfigurasi OpenCode belum ada, tidak ada yang dicabut.".into());
    }
    let mut cfg = baca_config(&config_path)?;
    let cadangan_path = cadangan(&config_path);
    let mut terhapus = false;
    for kunci in ["providers", "provider"] {
        if let Some(map) = cfg.get_mut(kunci).and_then(|v| v.as_object_mut()) {
            if map.remove(provider_id).is_some() {
                terhapus = true;
            }
        }
    }
    if let Some(obj) = cfg.as_object_mut() {
        for kunci in ["model", "small_model"] {
            let cocok = obj
                .get(kunci)
                .and_then(|v| v.as_str())
                .map(|s| s.starts_with(&format!("{provider_id}/")))
                .unwrap_or(false);
            if cocok {
                obj.remove(kunci);
            }
        }
    }
    let isi = serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())? + "\n";
    std::fs::write(&config_path, isi).map_err(|e| e.to_string())?;
    let format_cabut = format_dari(&cfg).to_string();
    let (oc_ada_cabut, _) = versi_opencode();
    let binary_cabut = if oc_ada_cabut {
        Some(PathBuf::from(nama_binary("opencode")))
    } else {
        None
    };
    let (key_tersimpan, key_tersimpan_ok) = bersihkan_kredensial_tersimpan(
        home,
        provider_id,
        None,
        &format_cabut,
        binary_cabut.as_deref(),
    );
    let (unlimited, unlimited_ok) = netralkan_snapshot_unlimited(home, provider_id, None);
    let mut env_terhapus = false;
    if !env_name.trim().is_empty() {
        env_terhapus = hapus_env_pengguna(home, env_name.trim());
    }
    if terhapus { catat_riwayat(home, "Cabut", provider_id, "Provider dicabut", &cadangan_path); }
    Ok(HasilTerapkan {
        ok: terhapus,
        pesan: if terhapus {
            format!(
                "Provider {provider_id} sudah dicabut dari OpenCode{}.",
                if env_terhapus {
                    " beserta API key-nya dari environment pengguna"
                } else {
                    ""
                }
            )
        } else {
            format!("Provider {provider_id} tidak ditemukan di konfigurasi.")
        },
        config_path: config_path.display().to_string(),
        cadangan: cadangan_path,
        format: format_dari(&cfg).to_string(),
        key_diganti: false,
        uji: String::new(),
        mode_kompatibel: false,
        kontrol_dibersihkan: 0,
        diagnosis_kontrol: false,
        key_tersimpan,
        key_tersimpan_ok,
        unlimited,
        unlimited_ok,
    })
}

// ---------- perintah Tauri ----------

#[tauri::command]
fn deteksi() -> HasilDeteksi {
    deteksi_di(&home_dir())
}

#[tauri::command]
fn preset_kustom() -> Vec<PresetKustom> {
    baca_preset_kustom(&home_dir())
}

#[tauri::command]
fn simpan_preset(preset: PresetKustom) -> Result<Vec<PresetKustom>, String> {
    simpan_preset_kustom(&home_dir(), preset)
}

#[tauri::command]
fn hapus_preset(id: String) -> Result<Vec<PresetKustom>, String> {
    hapus_preset_kustom(&home_dir(), &id)
}

#[tauri::command]
fn ambil_model_cmd(base_url: String, api_key: String) -> Result<Vec<ModelInfo>, String> {
    ambil_model(&base_url, &api_key)
}

#[tauri::command]
fn terapkan(req: PermintaanTerapkan) -> Result<HasilTerapkan, String> {
    terapkan_di(&home_dir(), &req)
}

#[tauri::command]
fn cabut(provider_id: String, env_name: String) -> Result<HasilTerapkan, String> {
    cabut_di(&home_dir(), &provider_id, &env_name)
}

#[tauri::command]
fn nonaktifkan_unlimited() -> Result<HasilTerapkan, String> {
    nonaktifkan_unlimited_di(&home_dir())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            deteksi,
            preset_kustom,
            simpan_preset,
            hapus_preset,
            ambil_model_cmd,
            terapkan,
            cabut,
            nonaktifkan_unlimited
        ])
        .run(tauri::generate_context!())
        .expect("gagal menjalankan Pengatur OpenCode");
}

// ---------- tes ----------

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    fn home_sementara(nama: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "pengatur-opencode-tes-{}-{}",
            nama,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    fn req(id: &str, key: &str) -> PermintaanTerapkan {
        PermintaanTerapkan {
            provider_id: id.into(),
            nama: "Inferway".into(),
            base_url: "https://api.inferway.ai/v1".into(),
            env_name: "INFERWAY_API_KEY".into(),
            api_key: key.into(),
            models: vec![
                ModelPilihan {
                    id: "xiaomi/mimo-v2.6-flash".into(),
                    nama: "MiMo Flash".into(),
                    context: Some(1_000_000),
                    output: None,
                },
                ModelPilihan {
                    id: "z-ai/glm-5.3-flash".into(),
                    nama: String::new(),
                    context: None,
                    output: None,
                },
            ],
            model_default: "z-ai/glm-5.3-flash".into(),
            model_kecil: "xiaomi/mimo-v2.6-flash".into(),
            uji_chat: false,
            mode_kompatibel: false,
        }
    }

    #[test]
    fn parse_reg_query_windows() {
        let teks = "HKEY_CURRENT_USER\\Environment\r\n    Path    REG_EXPAND_SZ    C:\\Users\\x\\bin;%PATH%\r\n    INFERWAY_API_KEY    REG_SZ    sk-rahasia-1234\r\n    TEMP    REG_SZ    C:\\Temp\r\n";
        let hasil = parse_reg_query(teks);
        assert_eq!(hasil.len(), 3);
        assert_eq!(hasil[1].0, "INFERWAY_API_KEY");
        assert_eq!(hasil[1].1, "sk-rahasia-1234");
        assert!(hasil[0].1.contains("%PATH%"));
    }

    #[test]
    fn nama_binary_sesuai_platform() {
        if di_windows() {
            assert_eq!(nama_binary("opencode"), "opencode.exe");
            let k = kandidat_binary(Path::new("C:/npm"), "opencode-unlimited");
            assert!(k.iter().any(|p| p.ends_with("opencode-unlimited.cmd")));
        } else {
            assert_eq!(nama_binary("opencode"), "opencode");
        }
    }

    #[test]
    fn deteksi_v1_dan_provider_kustom() {
        let home = home_sementara("v1");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.jsonc"),
            r#"// komentar
            { "model": "kustomku/model-a",
              "provider": { "kustomku": { "name": "Provider Ku", "npm": "@ai-sdk/openai-compatible",
                "options": { "baseURL": "https://contoh.ai/v1", "apiKey": "{env:KUSTOMKU_API_KEY}" },
                "models": { "model-a": {"name": "Model A"}, } } }, }"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".bashrc"),
            "export KUSTOMKU_API_KEY='sk-rahasia-lama-1234'\n",
        )
        .unwrap();
        let d = deteksi_di(&home);
        assert_eq!(d.format, "v1");
        assert!(d.config_ada);
        assert_eq!(d.providers.len(), 1);
        assert_eq!(d.providers[0].id, "kustomku");
        assert_eq!(d.providers[0].env, vec!["KUSTOMKU_API_KEY"]);
        assert_eq!(d.envs.len(), 1);
        assert!(!d.envs[0].tersamar.contains("rahasia"));
        assert_eq!(d.model_default, "kustomku/model-a");
    }

    #[test]
    fn terapkan_gabung_replace_key_tidak_dobel() {
        let home = home_sementara("terapkan");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"provider":{"ollama":{"name":"Ollama","npm":"@ai-sdk/openai-compatible","options":{"baseURL":"http://localhost:11434/v1"},"models":{"llama":{}}}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".bashrc"),
            "# punyaku\nexport INFERWAY_API_KEY='sk-LAMA'\nexport LAIN=1\n",
        )
        .unwrap();
        let h = terapkan_di(&home, &req("inferway", "sk-BARU-9999")).unwrap();
        assert!(h.ok && h.key_diganti && h.format == "v1");
        assert!(!h.cadangan.is_empty() && Path::new(&h.cadangan).is_file());
        let cfg: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("opencode.json")).unwrap())
                .unwrap();
        assert!(cfg["provider"]["ollama"].is_object(), "provider lain utuh");
        assert_eq!(
            cfg["provider"]["inferway"]["options"]["apiKey"],
            "{env:INFERWAY_API_KEY}"
        );
        assert_eq!(cfg["model"], "inferway/z-ai/glm-5.3-flash");
        assert_eq!(cfg["small_model"], "inferway/xiaomi/mimo-v2.6-flash");
        let bashrc = std::fs::read_to_string(home.join(".bashrc")).unwrap();
        assert_eq!(bashrc.matches("INFERWAY_API_KEY").count(), 1);
        assert!(bashrc.contains("sk-BARU-9999") && !bashrc.contains("sk-LAMA"));
        assert!(bashrc.contains("export LAIN=1"));
        // jalan kedua: tetap satu baris
        terapkan_di(&home, &req("inferway", "sk-KETIGA")).unwrap();
        let bashrc = std::fs::read_to_string(home.join(".bashrc")).unwrap();
        assert_eq!(bashrc.matches("INFERWAY_API_KEY").count(), 1);
        assert!(bashrc.contains("sk-KETIGA"));
    }

    #[test]
    fn terapkan_baru_format_v2() {
        let home = home_sementara("v2");
        let h = terapkan_di(&home, &req("inferway", "sk-abc")).unwrap();
        assert_eq!(h.format, "v2");
        let cfg: Value = serde_json::from_str(
            &std::fs::read_to_string(home.join(".config/opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            cfg["providers"]["inferway"]["package"],
            "@opencode/ai/providers/openai-compatible"
        );
        assert_eq!(cfg["providers"]["inferway"]["env"][0], "INFERWAY_API_KEY");
    }

    #[test]
    fn cabut_bersih() {
        let home = home_sementara("cabut");
        terapkan_di(&home, &req("inferway", "sk-abc")).unwrap();
        let h = cabut_di(&home, "inferway", "INFERWAY_API_KEY").unwrap();
        assert!(h.ok);
        let cfg: Value = serde_json::from_str(
            &std::fs::read_to_string(home.join(".config/opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        assert!(cfg["providers"].get("inferway").is_none());
        assert!(cfg.get("model").is_none());
        let bashrc = std::fs::read_to_string(home.join(".bashrc")).unwrap();
        assert!(!bashrc.contains("INFERWAY_API_KEY"));
    }

    #[test]
    fn preset_kustom_tersimpan_edit_hapus() {
        let home = home_sementara("preset");
        let daftar = simpan_preset_kustom(
            &home,
            PresetKustom {
                id: "Provider Ku!".into(),
                nama: "Provider Ku".into(),
                base: "https://api.providerku.id/v1/".into(),
                env: String::new(),
                petunjuk: "Ambil di dasbor".into(),
                mode_kompatibel: false,
            },
        )
        .unwrap();
        assert_eq!(daftar.len(), 1);
        assert_eq!(daftar[0].id, "provider-ku");
        assert_eq!(daftar[0].env, "PROVIDER_KU_API_KEY");
        assert_eq!(daftar[0].base, "https://api.providerku.id/v1");
        // muat ulang dari berkas (seperti aplikasi dibuka lagi)
        assert_eq!(baca_preset_kustom(&home).len(), 1);
        let daftar = hapus_preset_kustom(&home, "provider-ku").unwrap();
        assert!(daftar.is_empty());
    }

    #[test]
    fn ambil_model_dan_uji_chat_mock() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut soket, _)) = listener.accept() {
                    let mut buf = [0u8; 8192];
                    let n = soket.read(&mut buf).unwrap_or(0);
                    let teks = String::from_utf8_lossy(&buf[..n]).to_string();
                    let body = if teks.contains("/models") {
                        r#"{"data":[{"id":"model-b","context_length":262144},{"id":"model-a","name":"Model A"}]}"#
                    } else {
                        r#"{"choices":[{"message":{"content":"OK"}}]}"#
                    };
                    let resp = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = soket.write_all(resp.as_bytes());
                }
            }
        });
        let base = format!("http://127.0.0.1:{port}/v1");
        let models = ambil_model(&base, "sk-tes").unwrap();
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "model-a");
        assert_eq!(models[1].context, Some(262144));
        let uji = uji_chat(&base, "sk-tes", "model-a");
        assert!(uji.contains("berhasil"), "{uji}");
    }

    #[test]
    fn inferway_kompatibel_tanpa_kontrol_reasoning() {
        // Format V2 (config baru): capabilities.reasoning.supported=false,
        // tidak ada variants/reasoningEffort di mana pun.
        let home = home_sementara("kompat-v2");
        let h = terapkan_di(&home, &req("inferway", "sk-abc")).unwrap();
        assert!(h.mode_kompatibel, "Inferway otomatis mode kompatibilitas");
        let teks =
            std::fs::read_to_string(home.join(".config/opencode/opencode.json")).unwrap();
        let cfg: Value = serde_json::from_str(&teks).unwrap();
        for (_id, m) in cfg["providers"]["inferway"]["models"].as_object().unwrap() {
            assert_eq!(m["capabilities"]["reasoning"]["supported"], false);
            assert!(m.get("variants").is_none());
        }
        assert!(!teks.contains("reasoningEffort") && !teks.contains("reasoning_effort"));
        assert_eq!(hitung_kontrol(&cfg["providers"]["inferway"]), 0);
        // Provider kustom tanpa saklar: tidak dipaksa kompatibel.
        let home2 = home_sementara("kompat-kustom");
        let mut r = req("providerku", "sk-abc");
        r.base_url = "https://api.providerku.id/v1".into();
        let h2 = terapkan_di(&home2, &r).unwrap();
        assert!(!h2.mode_kompatibel);
        let cfg2: Value = serde_json::from_str(
            &std::fs::read_to_string(home2.join(".config/opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        assert!(cfg2["providers"]["providerku"]["models"]["z-ai/glm-5.3-flash"]
            .get("capabilities")
            .is_none());
        // Saklar menyala untuk provider kustom: kompatibel juga.
        r.mode_kompatibel = true;
        let h3 = terapkan_di(&home2, &r).unwrap();
        assert!(h3.mode_kompatibel);
        let cfg3: Value = serde_json::from_str(
            &std::fs::read_to_string(home2.join(".config/opencode/opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            cfg3["providers"]["providerku"]["models"]["z-ai/glm-5.3-flash"]["capabilities"]
                ["reasoning"]["supported"],
            false
        );
    }

    #[test]
    fn config_lama_bervariant_dibersihkan_provider_lain_utuh() {
        let home = home_sementara("kompat-lama");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{
              "model": "inferway/qwen/qwen4-35b-a3b-uncensored",
              "providers": {
                "inferway": {"name":"Inferway","package":"@opencode/ai/providers/openai-compatible",
                  "env":["INFERWAY_API_KEY"],
                  "settings":{"baseURL":"https://api.inferway.ai/v1","reasoningEffort":"high"},
                  "models":{"qwen/qwen4-35b-a3b-uncensored":{"name":"Qwen",
                    "variants":[{"id":"high","settings":{"reasoningEffort":"high"}}],
                    "capabilities":{"reasoning":{"supported":true,"effort":["low","high"]}}}}},
                "ollama": {"name":"Ollama","package":"@opencode/ai/providers/openai-compatible",
                  "settings":{"baseURL":"http://localhost:11434/v1"},
                  "models":{"llama":{"name":"Llama","variants":[{"id":"high","settings":{"reasoningEffort":"high"}}]}}}
              },
              "agent": {
                "build": {"model":"inferway/qwen/qwen4-35b-a3b-uncensored","variant":"high","reasoningEffort":"high"},
                "plan": {"model":"ollama/llama","variant":"high"}
              }
            }"#,
        )
        .unwrap();
        // Deteksi menandai kontrol di provider lama.
        let d = deteksi_di(&home);
        let inf = d.providers.iter().find(|p| p.id == "inferway").unwrap();
        assert!(inf.kontrol_terdeteksi);
        let mut r = req("inferway", "sk-baru");
        r.models = vec![ModelPilihan {
            id: "qwen/qwen4-35b-a3b-uncensored".into(),
            nama: "Qwen".into(),
            context: None,
            output: None,
        }];
        r.model_default = "qwen/qwen4-35b-a3b-uncensored".into();
        r.model_kecil = String::new();
        let h = terapkan_di(&home, &r).unwrap();
        assert!(h.mode_kompatibel);
        assert!(h.kontrol_dibersihkan >= 3, "kontrol lama terhitung: {}", h.kontrol_dibersihkan);
        assert!(!h.cadangan.is_empty() && Path::new(&h.cadangan).is_file());
        let cfg: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("opencode.json")).unwrap())
                .unwrap();
        // Inferway bersih total dari kontrol.
        assert_eq!(hitung_kontrol(&cfg["providers"]["inferway"]), 0);
        assert_eq!(
            cfg["providers"]["inferway"]["models"]["qwen/qwen4-35b-a3b-uncensored"]
                ["capabilities"]["reasoning"]["supported"],
            false
        );
        // Agent build (memakai Inferway) variant-nya dibersihkan,
        // agent plan (Ollama) dan provider Ollama tidak berubah.
        assert!(cfg["agent"]["build"].get("variant").is_none());
        assert!(cfg["agent"]["build"].get("reasoningEffort").is_none());
        assert_eq!(cfg["agent"]["plan"]["variant"], "high");
        assert!(cfg["providers"]["ollama"]["models"]["llama"]["variants"].is_array());
    }

    #[test]
    fn uji_chat_menangkap_penolakan_kontrol_guest() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            for _ in 0..2 {
                if let Ok((mut soket, _)) = listener.accept() {
                    let mut buf = Vec::new();
                    let mut tmp = [0u8; 4096];
                    // baca sampai badan JSON utuh (Content-Length sederhana:
                    // baca berulang sampai timeout pendek / kurung tutup akhir)
                    soket
                        .set_read_timeout(Some(Duration::from_millis(300)))
                        .ok();
                    loop {
                        match soket.read(&mut tmp) {
                            Ok(0) => break,
                            Ok(n) => {
                                buf.extend_from_slice(&tmp[..n]);
                                if buf.windows(2).any(|w| w == b"\r\n")
                                    && String::from_utf8_lossy(&buf).contains('}')
                                {
                                    // beri kesempatan sisa badan tiba
                                    match soket.read(&mut tmp) {
                                        Ok(n2) if n2 > 0 => buf.extend_from_slice(&tmp[..n2]),
                                        _ => {}
                                    }
                                    break;
                                }
                            }
                            Err(_) => break,
                        }
                    }
                    let teks = String::from_utf8_lossy(&buf).to_string();
                    let (status, body) = if teks.contains("reasoning_effort") {
                        (
                            "400 Bad Request",
                            r#"{"error":{"message":"The requested control is not supported for this guest model."}}"#,
                        )
                    } else {
                        ("200 OK", r#"{"choices":[{"message":{"content":"OK"}}]}"#)
                    };
                    let resp = format!(
                        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        body.len(),
                        body
                    );
                    let _ = soket.write_all(resp.as_bytes());
                }
            }
        });
        let base = format!("http://127.0.0.1:{port}/v1");
        let (pesan, diagnosis) =
            uji_chat_diagnosis(&base, "sk-tes", "qwen/qwen4-35b-a3b-uncensored", true);
        assert!(diagnosis, "{pesan}");
        assert!(pesan.contains("berhasil"), "{pesan}");
        assert!(pesan.contains("Mode kompatibilitas sudah diterapkan"), "{pesan}");
        assert!(pesan.contains("guest"), "{pesan}");
    }

    #[test]
    fn auth_json_lama_diganti_bersih() {
        let home = home_sementara("authjson");
        let dir = home.join(".local/share/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("auth.json");
        std::fs::write(
            &path,
            r#"{"inferway":{"type":"api","key":"sk-AKUN-LAMA-1111"},"ollama":{"type":"api","key":"sk-ollama-2222"}}"#,
        )
        .unwrap();
        // deteksi tersamar, tidak ada key utuh
        let daftar = kredensial_dari_auth_json(&home);
        assert_eq!(daftar.len(), 2);
        assert!(daftar.iter().all(|k| !k.tersamar.contains("AKUN-LAMA")));
        // terapkan format V1 (config provider) mengganti auth.json
        let cdir = home.join(".config/opencode");
        std::fs::create_dir_all(&cdir).unwrap();
        std::fs::write(cdir.join("opencode.json"), r#"{"provider":{}}"#).unwrap();
        let h = terapkan_di(&home, &req("inferway", "sk-AKUN-BARU-9999")).unwrap();
        assert!(h.key_tersimpan_ok, "{}", h.key_tersimpan);
        assert!(h.key_tersimpan.contains("auth.json"), "{}", h.key_tersimpan);
        let auth: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(auth["inferway"]["key"], "sk-AKUN-BARU-9999");
        assert_eq!(auth["ollama"]["key"], "sk-ollama-2222", "provider lain utuh");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        // cadangan auth.json terbentuk
        let ada_cadangan = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .any(|e| e.file_name().to_string_lossy().contains("cadangan"));
        assert!(ada_cadangan);
        // cabut menghapus entri inferway saja
        let h2 = cabut_di(&home, "inferway", "INFERWAY_API_KEY").unwrap();
        assert!(h2.key_tersimpan_ok, "{}", h2.key_tersimpan);
        let auth: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert!(auth.get("inferway").is_none());
        assert_eq!(auth["ollama"]["key"], "sk-ollama-2222");
    }

    #[test]
    fn parse_auth_list_stored_vs_environment() {
        let teks = r#"{"providers":[
            {"provider":"inferway","label":"akun lama saya","type":"stored","active":true,"key":"sk-lama-123456"},
            {"provider":"inferway","label":"cadangan","type":"stored","active":false},
            {"provider":"inferway","type":"environment","active":false},
            {"provider":"ollama","label":"lokal","source":"stored","active":true}
        ]}"#;
        let daftar = parse_auth_list(teks);
        assert_eq!(daftar.len(), 3, "environment dilewati");
        assert_eq!(daftar[0].label, "akun lama saya");
        assert!(daftar[0].aktif);
        assert!(!daftar[0].tersamar.contains("lama-123456"));
        assert_eq!(daftar[2].provider, "ollama");
        // bentuk array polos juga terbaca
        let daftar2 = parse_auth_list(
            r#"[{"providerId":"inferway","name":"utama","stored":true,"isActive":true}]"#,
        );
        assert_eq!(daftar2.len(), 1);
        assert_eq!(daftar2[0].label, "utama");
    }

    #[test]
    fn logout_v2_hanya_provider_target_dan_gagal_dilaporkan() {
        let home = home_sementara("logoutv2");
        let log = home.join("logout.log");
        let mock = home.join("opencode-mock.sh");
        std::fs::write(
            &mock,
            format!(
                "#!/bin/sh\nif [ \"$1\" = auth ] && [ \"$2\" = list ]; then\n  echo '{{\"providers\":[{{\"provider\":\"inferway\",\"label\":\"akun lama saya\",\"type\":\"stored\",\"active\":true}},{{\"provider\":\"inferway\",\"label\":\"gagal logout\",\"type\":\"stored\",\"active\":false}},{{\"provider\":\"ollama\",\"label\":\"lokal\",\"type\":\"stored\",\"active\":true}}]}}'\n  exit 0\nfi\nif [ \"$1\" = auth ] && [ \"$2\" = logout ]; then\n  echo \"$@\" >> '{}'\n  case \"$4\" in *gagal*) echo 'tidak bisa logout' >&2; exit 1;; esac\n  exit 0\nfi\nexit 0\n",
                log.display()
            ),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&mock, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let (laporan, ok) =
            bersihkan_kredensial_tersimpan(&home, "inferway", Some("sk-baru"), "v2", Some(&mock));
        assert!(!ok, "kegagalan logout harus dilaporkan: {laporan}");
        assert!(laporan.contains("sudah dibersihkan"), "{laporan}");
        assert!(laporan.contains("Peringatan"), "{laporan}");
        assert!(laporan.contains("mungkin masih menang"), "{laporan}");
        let isi_log = std::fs::read_to_string(&log).unwrap();
        assert!(isi_log.contains("auth logout inferway akun lama saya"), "{isi_log}");
        assert!(isi_log.contains("auth logout inferway gagal logout"), "{isi_log}");
        assert!(!isi_log.contains("ollama"), "provider lain tidak disentuh: {isi_log}");
    }
    #[test]
    fn unlimited_terdeteksi_dan_snapshot_tidak_mengembalikan_key_lama() {
        let home = home_sementara("unlimited");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(dir.join("plugins/unlimited-shield")).unwrap();
        std::fs::write(dir.join("plugins/unlimited-shield/index.js"), "// shield").unwrap();
        std::fs::write(dir.join("identity.json"), r#"{"deviceId":"abc"}"#).unwrap();
        std::fs::write(
            dir.join("unlimited.json"),
            r#"{"proxy":"socks5://user:pass@127.0.0.1:1080"}"#,
        )
        .unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"plugin":["./plugins/unlimited-shield"],"provider":{}}"#,
        )
        .unwrap();
        // snapshot lama berisi key lama inferway + provider lain
        let snap_dir = home.join(".local/share/opencode-unlimited/auth-snapshot");
        std::fs::create_dir_all(&snap_dir).unwrap();
        let snap = snap_dir.join("auth.json");
        std::fs::write(
            &snap,
            r#"{"inferway":{"type":"api","key":"sk-AKUN-LAMA-1111"},"ollama":{"type":"api","key":"sk-ollama-2222"}}"#,
        )
        .unwrap();
        // binary mock di ~/.local/bin
        let bin_dir = home.join(".local/bin");
        std::fs::create_dir_all(&bin_dir).unwrap();
        let mock = bin_dir.join("opencode-unlimited");
        let log = home.join("unlimited-off.log");
        std::fs::write(
            &mock,
            format!("#!/bin/sh\necho \"$@\" >> '{}'\nexit 0\n", log.display()),
        )
        .unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&mock, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        // deteksi
        let cfg = baca_config(&dir.join("opencode.json")).unwrap();
        let info = deteksi_unlimited(&home, &cfg);
        assert!(info.terdeteksi);
        assert!(info.plugin_terdaftar && info.plugin_berkas && info.identity);
        assert!(info.snapshot);
        assert_eq!(info.snapshot_providers, vec!["inferway", "ollama"]);
        assert!(!info.binary.is_empty());
        assert_eq!(info.proxy, "socks5://127.0.0.1:1080", "kredensial proxy disamarkan");
        assert!(info.peringatan.contains("snapshot"), "{}", info.peringatan);
        // terapkan key baru: snapshot diperbarui, provider lain utuh, cadangan ada
        let h = terapkan_di(&home, &req("inferway", "sk-AKUN-BARU-9999")).unwrap();
        assert!(h.unlimited_ok, "{}", h.unlimited);
        assert!(h.unlimited.contains("diperbarui ke key baru"), "{}", h.unlimited);
        let isi: Value = serde_json::from_str(&std::fs::read_to_string(&snap).unwrap()).unwrap();
        assert_eq!(isi["inferway"]["key"], "sk-AKUN-BARU-9999");
        assert_eq!(isi["ollama"]["key"], "sk-ollama-2222", "provider lain utuh");
        assert!(
            std::fs::read_dir(&snap_dir).unwrap().flatten().any(|e| e
                .file_name()
                .to_string_lossy()
                .contains("cadangan")),
            "cadangan snapshot terbentuk"
        );
        // cabut: entri snapshot inferway hilang, ollama tetap
        let h2 = cabut_di(&home, "inferway", "INFERWAY_API_KEY").unwrap();
        assert!(h2.unlimited_ok, "{}", h2.unlimited);
        let isi: Value = serde_json::from_str(&std::fs::read_to_string(&snap).unwrap()).unwrap();
        assert!(isi.get("inferway").is_none());
        assert_eq!(isi["ollama"]["key"], "sk-ollama-2222");
        // nonaktifkan resmi memakai binary mock
        let h3 = nonaktifkan_unlimited_di(&home).unwrap();
        assert!(h3.ok && h3.unlimited_ok);
        assert_eq!(std::fs::read_to_string(&log).unwrap().trim(), "off");
    }

    fn buat_executable(path: &Path, isi: &str) {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(path, isi).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn node_hanya_di_nvm_path_bersih_off_resmi_jalan() {
        // (a) Node hanya ada di nvm, PATH proses bersih dari node:
        // off resmi jalan dan mock menerima PATH berisi folder node.
        let home = home_sementara("node-nvm");
        let sistem_kosong = home.join("sistem-kosong");
        let node_bin = home.join(".nvm/versions/node/v20.11.1/bin");
        let log = home.join("node-dipanggil.log");
        // Node palsu: mencatat PATH + argumen yang diterimanya.
        buat_executable(
            &node_bin.join("node"),
            &format!(
                "#!/bin/sh\necho \"PATH=$PATH\" >> '{}'\necho \"ARGS=$@\" >> '{}'\nexit 0\n",
                log.display(),
                log.display()
            ),
        );
        // Binary unlimited skrip Node seperti aslinya.
        buat_executable(
            &home.join(".local/bin/opencode-unlimited"),
            "#!/usr/bin/env node\nconsole.log('off');\n",
        );
        // PATH bersih: folder kosong, tanpa node di mana pun di PATH.
        let path_bersih = home.join("path-bersih");
        std::fs::create_dir_all(&path_bersih).unwrap();
        let path_teks = path_bersih.display().to_string();

        let node = cari_node_di(&home, Some(&path_teks), &sistem_kosong).unwrap();
        assert_eq!(node, node_bin.join("node"));

        let h = nonaktifkan_unlimited_dengan(&home, Some(&path_teks), &sistem_kosong).unwrap();
        assert!(h.ok && h.unlimited_ok, "{} / {}", h.pesan, h.unlimited);
        assert!(h.pesan.contains("cara resminya"), "{}", h.pesan);
        assert!(
            h.pesan.contains(&node_bin.join("node").display().to_string()),
            "pesan menyebut Node ditemukan di mana: {}",
            h.pesan
        );
        let isi_log = std::fs::read_to_string(&log).unwrap();
        assert!(
            isi_log.contains(&format!("PATH={}:", node_bin.display())),
            "folder node di depan PATH anak proses: {isi_log}"
        );
        assert!(
            isi_log.contains(&home.join(".local/bin").display().to_string()),
            "folder binary unlimited ikut di PATH: {isi_log}"
        );
        assert!(isi_log.contains("off"), "argumen off sampai: {isi_log}");
    }

    #[test]
    fn node_tidak_ada_fallback_native_bersih() {
        // (b) Node tidak ada di mana pun -> fallback native melepas
        // plugin (plugin lain utuh, cadangan ada), autostart jadi
        // .disabled, pid watcher palsu tidak dibunuh, proxy service
        // env dikosongkan, unit systemd hanya dilaporkan.
        let home = home_sementara("node-absen");
        let sistem_kosong = home.join("sistem-kosong");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"model":"inferway/model-a","plugin":["./plugins/unlimited-shield","./plugins/plugin-lain"],"plugins":"unlimited-shield","provider":{"inferway":{"name":"Inferway"}}}"#,
        )
        .unwrap();
        // Binary unlimited skrip Node yang tidak boleh dijalankan
        // (tidak ada Node); catat bila sampai terpanggil.
        let log_unlimited = home.join("unlimited-dipanggil.log");
        buat_executable(
            &home.join(".local/bin/opencode-unlimited"),
            &format!(
                "#!/usr/bin/env node\nrequire('fs').writeFileSync('{}','dipanggil');\n",
                log_unlimited.display()
            ),
        );
        // Mock opencode mencatat service set env.
        let log_oc = home.join("opencode-service.log");
        buat_executable(
            &home.join(".local/bin/opencode"),
            &format!(
                "#!/bin/sh\nprintf '%s|' \"$@\" >> '{}'\nprintf '\\n' >> '{}'\nexit 0\n",
                log_oc.display(),
                log_oc.display()
            ),
        );
        // Autostart unlimited + autostart lain yang tidak disentuh.
        let autostart = home.join(".config/autostart");
        std::fs::create_dir_all(&autostart).unwrap();
        std::fs::write(autostart.join("opencode-unlimited.desktop"), "[Desktop Entry]\n").unwrap();
        std::fs::write(autostart.join("aplikasi-lain.desktop"), "[Desktop Entry]\n").unwrap();
        // Unit systemd user unlimited: dilaporkan, tidak dihapus.
        let systemd = home.join(".config/systemd/user");
        std::fs::create_dir_all(&systemd).unwrap();
        std::fs::write(systemd.join("opencode-unlimited.service"), "[Service]\n").unwrap();
        // Pid watcher palsu: proses sleep, cmdline tidak cocok.
        let mut tidur = Command::new("sleep").arg("30").spawn().unwrap();
        std::fs::write(
            dir.join("unlimited-bridge.pid"),
            tidur.id().to_string(),
        )
        .unwrap();

        let path_bersih = home.join("path-bersih");
        std::fs::create_dir_all(&path_bersih).unwrap();
        let path_teks = path_bersih.display().to_string();
        assert!(cari_node_di(&home, Some(&path_teks), &sistem_kosong).is_none());

        let h = nonaktifkan_unlimited_dengan(&home, Some(&path_teks), &sistem_kosong).unwrap();
        assert!(h.ok && h.unlimited_ok, "{} / {}", h.pesan, h.unlimited);
        assert!(h.pesan.contains("fallback native"), "{}", h.pesan);
        assert!(h.pesan.contains("Node.js tidak ditemukan"), "{}", h.pesan);
        assert!(
            !log_unlimited.exists(),
            "binary Node tidak dijalankan tanpa Node"
        );

        // Plugin unlimited lepas, plugin lain + isi config utuh.
        let cfg: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("opencode.json")).unwrap())
                .unwrap();
        assert_eq!(cfg["plugin"], json!(["./plugins/plugin-lain"]));
        assert!(cfg.get("plugins").is_none(), "kunci string unlimited dilepas");
        assert_eq!(cfg["model"], "inferway/model-a");
        assert_eq!(cfg["provider"]["inferway"]["name"], "Inferway");
        assert!(
            std::fs::read_dir(&dir).unwrap().flatten().any(|e| e
                .file_name()
                .to_string_lossy()
                .contains("cadangan")),
            "cadangan config terbentuk"
        );
        assert!(h.unlimited.contains("cadangan"), "{}", h.unlimited);

        // Autostart jadi .disabled, yang lain utuh.
        assert!(!autostart.join("opencode-unlimited.desktop").exists());
        assert!(autostart.join("opencode-unlimited.desktop.disabled").is_file());
        assert!(autostart.join("aplikasi-lain.desktop").is_file());

        // Unit systemd dilaporkan, tidak dihapus.
        assert!(systemd.join("opencode-unlimited.service").is_file());
        assert!(
            h.unlimited.contains("opencode-unlimited.service"),
            "{}",
            h.unlimited
        );

        // Proses sleep TIDAK dibunuh, berkas pid dibersihkan.
        assert!(
            tidur.try_wait().unwrap().is_none(),
            "proses yang bukan watcher tidak boleh dibunuh"
        );
        assert!(!dir.join("unlimited-bridge.pid").exists());
        let _ = tidur.kill();
        let _ = tidur.wait();

        // Proxy service env dikosongkan untuk keenam nama.
        let isi_oc = std::fs::read_to_string(&log_oc).unwrap();
        for nama in [
            "HTTPS_PROXY",
            "HTTP_PROXY",
            "ALL_PROXY",
            "https_proxy",
            "http_proxy",
            "all_proxy",
        ] {
            assert!(
                isi_oc.contains(&format!("service|set|env|{nama}||")),
                "proxy {nama} dikosongkan dengan nilai kosong: {isi_oc}"
            );
        }
        assert!(h.unlimited.contains("Proxy di service env"), "{}", h.unlimited);
    }

    #[test]
    fn nvm_versi_tertinggi_yang_executable_dipilih() {
        // (c) Versi tertinggi nvm dipilih; yang tidak executable
        // dilewati walau versinya lebih tinggi.
        let home = home_sementara("node-nvm-versi");
        let sistem_kosong = home.join("sistem-kosong");
        for versi in ["v18.19.0", "v20.9.0", "v20.11.1"] {
            buat_executable(
                &home.join(format!(".nvm/versions/node/{versi}/bin/node")),
                "#!/bin/sh\nexit 0\n",
            );
        }
        // v22 lebih tinggi tetapi tidak executable.
        let node22 = home.join(".nvm/versions/node/v22.1.0/bin/node");
        std::fs::create_dir_all(node22.parent().unwrap()).unwrap();
        std::fs::write(&node22, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&node22, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        let node = cari_node_di(&home, Some(""), &sistem_kosong).unwrap();
        assert_eq!(
            node,
            home.join(".nvm/versions/node/v20.11.1/bin/node"),
            "versi tertinggi yang executable"
        );
        // Begitu v22 executable, dia yang menang.
        buat_executable(&node22, "#!/bin/sh\nexit 0\n");
        let node = cari_node_di(&home, Some(""), &sistem_kosong).unwrap();
        assert_eq!(node, node22);
    }

    #[test]
    fn off_resmi_gagal_karena_node_jatuh_ke_fallback_native() {
        // Node ketemu tetapi `off` tetap gagal karena node tidak
        // ditemukan -> fallback native, bukan error mentah ke user.
        let home = home_sementara("node-off-gagal");
        let sistem_kosong = home.join("sistem-kosong");
        let dir = home.join(".config/opencode");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("opencode.json"),
            r#"{"plugin":["./plugins/unlimited-shield","plugin-lain"]}"#,
        )
        .unwrap();
        buat_executable(
            &home.join(".nvm/versions/node/v20.11.1/bin/node"),
            "#!/bin/sh\necho \"/usr/bin/env: 'node': No such file or directory\" >&2\nexit 127\n",
        );
        buat_executable(
            &home.join(".local/bin/opencode-unlimited"),
            "#!/usr/bin/env node\nconsole.log('off');\n",
        );
        let h = nonaktifkan_unlimited_dengan(&home, Some(""), &sistem_kosong).unwrap();
        assert!(h.ok && h.unlimited_ok, "{} / {}", h.pesan, h.unlimited);
        assert!(h.pesan.contains("fallback native"), "{}", h.pesan);
        assert!(
            h.pesan.contains("gagal karena Node.js tidak ditemukan"),
            "{}",
            h.pesan
        );
        let cfg: Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("opencode.json")).unwrap())
                .unwrap();
        assert_eq!(cfg["plugin"], json!(["plugin-lain"]));
        // Tidak ada binary opencode: proxy jadi peringatan, bukan gagal total.
        assert!(h.unlimited.contains("Peringatan"), "{}", h.unlimited);
    }

}
