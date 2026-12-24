// CrosshairFR 4 - viseur en overlay pour Windows
// Sans argument : le viseur (leger). --editeur : l'interface. --stop : tout arreter.
#![windows_subsystem = "windows"]
#![allow(clippy::too_many_arguments)]

use base64::engine::general_purpose::URL_SAFE;
use base64::Engine;
use eframe::egui;
use egui::{pos2, vec2, Color32, RichText, Sense, Stroke, Ui};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime};

// ===========================================================================
// Windows
// ===========================================================================
type H = isize;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Point {
    x: i32,
    y: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rect {
    l: i32,
    t: i32,
    r: i32,
    b: i32,
}

#[repr(C)]
struct Msg {
    hwnd: H,
    message: u32,
    wparam: usize,
    lparam: isize,
    time: u32,
    pt: Point,
}

type WndProc = unsafe extern "system" fn(H, u32, usize, isize) -> isize;
type EnumEcran = unsafe extern "system" fn(H, H, *mut Rect, isize) -> i32;
type EnumFenetre = unsafe extern "system" fn(H, isize) -> i32;

#[repr(C)]
struct WndClass {
    style: u32,
    procedure: Option<WndProc>,
    extra_classe: i32,
    extra_fenetre: i32,
    instance: H,
    icone: H,
    curseur: H,
    fond: H,
    menu: *const u16,
    nom: *const u16,
}

#[repr(C)]
#[derive(Default)]
struct MonitorInfo {
    taille: u32,
    moniteur: Rect,
    travail: Rect,
    drapeaux: u32,
}

#[repr(C)]
#[derive(Default)]
struct BitmapInfo {
    taille: u32,
    largeur: i32,
    hauteur: i32,
    plans: u16,
    bits: u16,
    compression: u32,
    taille_image: u32,
    ppm_x: i32,
    ppm_y: i32,
    utilisees: u32,
    importantes: u32,
    couleurs: u32,
}

#[repr(C)]
struct Blend {
    operation: u8,
    drapeaux: u8,
    alpha: u8,
    format: u8,
}

#[repr(C)]
struct NotifyIcon {
    taille: u32,
    hwnd: H,
    id: u32,
    drapeaux: u32,
    message: u32,
    icone: H,
    bulle: [u16; 128],
    etat: u32,
    masque_etat: u32,
    info: [u16; 256],
    version: u32,
    titre_info: [u16; 64],
    drapeaux_info: u32,
    guid: [u32; 4],
    icone_info: H,
}

#[link(name = "user32")]
extern "system" {
    fn SetProcessDpiAwarenessContext(c: isize) -> i32;
    fn RegisterClassW(c: *const WndClass) -> u16;
    fn CreateWindowExW(
        ex: u32, classe: *const u16, titre: *const u16, style: u32, x: i32, y: i32, l: i32, h: i32,
        parent: H, menu: H, inst: H, param: *const u8,
    ) -> H;
    fn DestroyWindow(h: H) -> i32;
    fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    fn GetMessageW(m: *mut Msg, h: H, min: u32, max: u32) -> i32;
    fn TranslateMessage(m: *const Msg) -> i32;
    fn DispatchMessageW(m: *const Msg) -> isize;
    fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32;
    fn RegisterWindowMessageW(nom: *const u16) -> u32;
    fn FindWindowW(classe: *const u16, titre: *const u16) -> H;
    fn SetTimer(h: H, id: usize, ms: u32, f: isize) -> usize;
    fn KillTimer(h: H, id: usize) -> i32;
    fn RegisterHotKey(h: H, id: i32, modif: u32, vk: u32) -> i32;
    fn UnregisterHotKey(h: H, id: i32) -> i32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetForegroundWindow() -> H;
    fn SetForegroundWindow(h: H) -> i32;
    fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    fn GetClientRect(h: H, r: *mut Rect) -> i32;
    fn ClientToScreen(h: H, p: *mut Point) -> i32;
    fn GetClassNameW(h: H, s: *mut u16, n: i32) -> i32;
    fn IsWindowVisible(h: H) -> i32;
    fn GetWindowTextLengthW(h: H) -> i32;
    fn EnumWindows(f: EnumFenetre, p: isize) -> i32;
    fn EnumDisplayMonitors(dc: H, r: *const Rect, f: EnumEcran, p: isize) -> i32;
    fn GetMonitorInfoW(m: H, i: *mut MonitorInfo) -> i32;
    fn UpdateLayeredWindow(
        h: H, dst: H, pos: *const Point, taille: *const Point, src: H, psrc: *const Point, cle: u32,
        blend: *const Blend, drapeaux: u32,
    ) -> i32;
    fn SetWindowPos(h: H, apres: H, x: i32, y: i32, l: i32, ht: i32, drapeaux: u32) -> i32;
    fn ShowWindow(h: H, c: i32) -> i32;
    fn CreatePopupMenu() -> H;
    fn AppendMenuW(m: H, drapeaux: u32, id: usize, texte: *const u16) -> i32;
    fn TrackPopupMenu(m: H, dr: u32, x: i32, y: i32, res: i32, h: H, r: *const Rect) -> i32;
    fn DestroyMenu(m: H) -> i32;
    fn GetCursorPos(p: *mut Point) -> i32;
    fn CreateIconFromResourceEx(d: *const u8, n: u32, icone: i32, v: u32, l: i32, h: i32, f: u32) -> H;
}

#[link(name = "gdi32")]
extern "system" {
    fn CreateCompatibleDC(dc: H) -> H;
    fn DeleteDC(dc: H) -> i32;
    fn CreateDIBSection(dc: H, i: *const BitmapInfo, u: u32, bits: *mut *mut u8, s: H, o: u32) -> H;
    fn SelectObject(dc: H, o: H) -> H;
    fn DeleteObject(o: H) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(action: u32, d: *const NotifyIcon) -> i32;
}

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(n: *const u16) -> H;
    fn OpenProcess(acces: u32, herite: i32, pid: u32) -> H;
    fn CloseHandle(h: H) -> i32;
    fn QueryFullProcessImageNameW(h: H, f: u32, s: *mut u16, n: *mut u32) -> i32;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegSetKeyValueW(k: H, sous: *const u16, nom: *const u16, t: u32, d: *const u16, n: u32) -> i32;
    fn RegDeleteKeyValueW(k: H, sous: *const u16, nom: *const u16) -> i32;
    fn RegGetValueW(
        k: H, sous: *const u16, nom: *const u16, f: u32, t: *mut u32, d: *mut u8, n: *mut u32,
    ) -> i32;
}

const HKCU: H = 0x8000_0001u32 as i32 as isize;
const CLE_RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const CLASSE: &str = "CrosshairFR4_Overlay";
const TITRE_EDITEUR: &str = "CrosshairFR - Éditeur";

const M_RECHARGER: u32 = 0x8001;
const M_STOP: u32 = 0x8002;
const M_TRAY: u32 = 0x8003;
const M_ECRAN: u32 = 0x8004;
const M_OUVRIR: u32 = 0x8005;
const M_TEST: u32 = 0x8006;
const M_BASCULER: u32 = 0x8007;
const M_TRAY_CLIC: u32 = 0x8008;
const M_TRAY_REFAIRE: u32 = 0x8009;

fn large(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn copier_large(cible: &mut [u16], s: &str) {
    let max = cible.len() - 1;
    for (c, u) in cible[..max].iter_mut().zip(s.encode_utf16()) {
        *c = u;
    }
}

fn fenetre_overlay() -> H {
    unsafe { FindWindowW(large(CLASSE).as_ptr(), std::ptr::null()) }
}

fn fenetre_editeur() -> H {
    unsafe { FindWindowW(std::ptr::null(), large(TITRE_EDITEUR).as_ptr()) }
}

fn prevenir_overlay(message: u32) {
    let h = fenetre_overlay();
    if h != 0 {
        unsafe { PostMessageW(h, message, 0, 0) };
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Zone {
    x: i32,
    y: i32,
    l: i32,
    h: i32,
}

unsafe extern "system" fn rappel_ecran(m: H, _dc: H, _r: *mut Rect, p: isize) -> i32 {
    let liste = &mut *(p as *mut Vec<(bool, Zone)>);
    let mut i = MonitorInfo { taille: std::mem::size_of::<MonitorInfo>() as u32, ..Default::default() };
    if GetMonitorInfoW(m, &mut i) != 0 {
        let r = i.moniteur;
        liste.push((i.drapeaux & 1 == 0, Zone { x: r.l, y: r.t, l: r.r - r.l, h: r.b - r.t }));
    }
    1
}

/// Tous les ecrans, le principal en premier.
fn lister_ecrans() -> Vec<Zone> {
    let mut liste: Vec<(bool, Zone)> = Vec::new();
    unsafe { EnumDisplayMonitors(0, std::ptr::null(), rappel_ecran, &mut liste as *mut _ as isize) };
    liste.sort_by_key(|(second, z)| (*second, z.x, z.y));
    if liste.is_empty() {
        return vec![Zone { x: 0, y: 0, l: 1920, h: 1080 }];
    }
    liste.into_iter().map(|(_, z)| z).collect()
}

/// Nom du programme (en minuscules) auquel appartient une fenetre.
fn exe_de(h: H) -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(0x1000, 0, pid);
        if p == 0 {
            return String::new();
        }
        let mut s = [0u16; 1024];
        let mut n = s.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, s.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 {
            return String::new();
        }
        let chemin = String::from_utf16_lossy(&s[..n as usize]);
        chemin.rsplit('\\').next().unwrap_or("").to_lowercase()
    }
}

fn mon_exe() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

unsafe extern "system" fn rappel_fenetre(h: H, p: isize) -> i32 {
    let liste = &mut *(p as *mut Vec<String>);
    if IsWindowVisible(h) != 0 && GetWindowTextLengthW(h) > 0 {
        let exe = exe_de(h);
        if !exe.is_empty() && !liste.contains(&exe) {
            liste.push(exe);
        }
    }
    1
}

fn programmes_ouverts() -> Vec<String> {
    let mut liste: Vec<String> = Vec::new();
    unsafe { EnumWindows(rappel_fenetre, &mut liste as *mut _ as isize) };
    let moi = mon_exe();
    liste.retain(|e| *e != moi && e != "explorer.exe" && e != "textinputhost.exe");
    liste.sort();
    liste
}

/// Zone interieure d'une fenetre, si elle ressemble a un jeu.
fn zone_fenetre(h: H) -> Option<Zone> {
    unsafe {
        let mut nom = [0u16; 128];
        let n = GetClassNameW(h, nom.as_mut_ptr(), 128).max(0) as usize;
        let nom = String::from_utf16_lossy(&nom[..n]);
        if ["Progman", "WorkerW", "Shell_TrayWnd", "XamlExplorerHostIslandWindow"].contains(&nom.as_str()) {
            return None;
        }
        let mut r = Rect::default();
        let mut p = Point::default();
        if GetClientRect(h, &mut r) == 0 || ClientToScreen(h, &mut p) == 0 || r.r < 300 || r.b < 200 {
            return None;
        }
        Some(Zone { x: p.x, y: p.y, l: r.r, h: r.b })
    }
}

fn demarrage_actif() -> bool {
    unsafe {
        RegGetValueW(
            HKCU, large(CLE_RUN).as_ptr(), large("CrosshairFR").as_ptr(), 2, std::ptr::null_mut(),
            std::ptr::null_mut(), std::ptr::null_mut(),
        ) == 0
    }
}

fn regler_demarrage(actif: bool) -> bool {
    let (cle, nom) = (large(CLE_RUN), large("CrosshairFR"));
    unsafe {
        if !actif {
            return RegDeleteKeyValueW(HKCU, cle.as_ptr(), nom.as_ptr()) == 0;
        }
        let Ok(exe) = std::env::current_exe() else { return false };
        let val = large(&format!("\"{}\"", exe.display()));
        RegSetKeyValueW(HKCU, cle.as_ptr(), nom.as_ptr(), 1, val.as_ptr(), (val.len() * 2) as u32) == 0
    }
}

// ===========================================================================
// Reglages d'un viseur
// ===========================================================================
type Rgb = [u8; 3];

fn lire_couleur(s: &str) -> Option<Rgb> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let n = u32::from_str_radix(s, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn ecrire_couleur(c: &Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

trait Champ: Sized {
    fn lire(v: &Value, bas: i32, haut: i32) -> Option<Self>;
    fn ecrire(&self) -> Value;
}

impl Champ for bool {
    fn lire(v: &Value, _: i32, _: i32) -> Option<Self> {
        v.as_bool()
    }
    fn ecrire(&self) -> Value {
        json!(*self)
    }
}

impl Champ for i32 {
    fn lire(v: &Value, bas: i32, haut: i32) -> Option<Self> {
        v.as_f64().map(|x| (x as i32).clamp(bas, haut))
    }
    fn ecrire(&self) -> Value {
        json!(*self)
    }
}

impl Champ for Rgb {
    fn lire(v: &Value, _: i32, _: i32) -> Option<Self> {
        lire_couleur(v.as_str()?)
    }
    fn ecrire(&self) -> Value {
        json!(ecrire_couleur(self))
    }
}

macro_rules! viseur {
    ($($nom:ident : $t:ty = $def:expr, $bas:expr, $haut:expr;)*) => {
        #[derive(Clone, PartialEq)]
        struct Viseur {
            mode_pixels: bool,
            pixels: BTreeMap<(i32, i32), Rgb>,
            $($nom: $t,)*
        }

        impl Default for Viseur {
            fn default() -> Self {
                Viseur { mode_pixels: false, pixels: BTreeMap::new(), $($nom: $def,)* }
            }
        }

        impl Viseur {
            fn lire_champs(&mut self, v: &Value) {
                $(if let Some(x) = v.get(stringify!($nom)).and_then(|x| <$t as Champ>::lire(x, $bas, $haut)) {
                    self.$nom = x;
                })*
            }

            /// N'ecrit que ce qui differe des valeurs par defaut.
            fn ecrire_champs(&self, m: &mut Map<String, Value>) {
                let d = Viseur::default();
                $(if self.$nom != d.$nom {
                    m.insert(stringify!($nom).to_string(), Champ::ecrire(&self.$nom));
                })*
            }
        }
    };
}

const VERT: Rgb = [0, 255, 102];

viseur! {
    lignes: bool = true, 0, 0;
    longueur: i32 = 6, 1, 60;
    epaisseur: i32 = 2, 1, 20;
    ecart: i32 = 3, 0, 40;
    angle: i32 = 0, 0, 90;
    haut: bool = true, 0, 0;
    bas: bool = true, 0, 0;
    gauche: bool = true, 0, 0;
    droite: bool = true, 0, 0;
    couleur: Rgb = VERT, 0, 0;
    externes: bool = false, 0, 0;
    ext_longueur: i32 = 3, 1, 60;
    ext_epaisseur: i32 = 2, 1, 20;
    ext_ecart: i32 = 12, 0, 60;
    ext_couleur: Rgb = VERT, 0, 0;
    point: bool = false, 0, 0;
    point_taille: i32 = 2, 1, 30;
    point_rond: bool = false, 0, 0;
    point_couleur: Rgb = VERT, 0, 0;
    cercle: bool = false, 0, 0;
    cercle_rayon: i32 = 10, 2, 60;
    cercle_epaisseur: i32 = 2, 1, 15;
    cercle_couleur: Rgb = VERT, 0, 0;
    contour: bool = true, 0, 0;
    contour_taille: i32 = 1, 1, 5;
    contour_couleur: Rgb = [0, 0, 0], 0, 0;
    contour_opacite: i32 = 100, 10, 100;
    lisse: bool = false, 0, 0;
    opacite: i32 = 100, 10, 100;
    parite_auto: bool = true, 0, 0;
    dx: i32 = 0, -500, 500;
    dy: i32 = 0, -500, 500;
    tir: bool = false, 0, 0;
    tir_ecart: i32 = 5, 1, 20;
    tir_couleur_active: bool = false, 0, 0;
    tir_couleur: Rgb = [255, 32, 32], 0, 0;
    masquer_visee: bool = false, 0, 0;
    arc_en_ciel: bool = false, 0, 0;
    grille: i32 = 20, 5, 81;
    zoom: i32 = 1, 1, 4;
}

impl Viseur {
    fn lire(v: &Value) -> Self {
        let mut r = Viseur::default();
        r.lire_champs(v);
        r.mode_pixels = v.get("mode").and_then(Value::as_str) == Some("pixels");
        if let Some(p) = v.get("pixels").and_then(Value::as_object) {
            for (cle, coul) in p {
                let Some((x, y)) = cle.split_once(',') else { continue };
                let (Ok(x), Ok(y)) = (x.parse::<i32>(), y.parse::<i32>()) else { continue };
                let Some(c) = coul.as_str().and_then(lire_couleur) else { continue };
                if (0..r.grille).contains(&x) && (0..r.grille).contains(&y) {
                    r.pixels.insert((x, y), c);
                }
            }
        }
        r
    }

    fn ecrire(&self) -> Value {
        let mut m = Map::new();
        if self.mode_pixels {
            m.insert("mode".into(), json!("pixels"));
        }
        self.ecrire_champs(&mut m);
        if !self.pixels.is_empty() {
            let p: Map<String, Value> = self
                .pixels
                .iter()
                .map(|((x, y), c)| (format!("{x},{y}"), json!(ecrire_couleur(c))))
                .collect();
            m.insert("pixels".into(), Value::Object(p));
        }
        Value::Object(m)
    }

    fn vers_code(&self) -> String {
        let texte = self.ecrire().to_string();
        let z = miniz_oxide::deflate::compress_to_vec_zlib(texte.as_bytes(), 9);
        format!("CFR2-{}", URL_SAFE.encode(z))
    }

    /// Accepte un code CrosshairFR ou un code de viseur Valorant.
    fn depuis_code(code: &str) -> Option<Self> {
        let code: String = code.split_whitespace().collect();
        if let Some(c) = code.strip_prefix("CFR2-") {
            let z = URL_SAFE.decode(c).ok()?;
            let d = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&z, 1_000_000).ok()?;
            let v: Value = serde_json::from_slice(&d).ok()?;
            return v.is_object().then(|| Viseur::lire(&v));
        }
        if code.starts_with("0;") {
            return depuis_valorant(&code);
        }
        None
    }

    fn toutes_couleurs(&mut self, c: Rgb) {
        self.couleur = c;
        self.ext_couleur = c;
        self.point_couleur = c;
        self.cercle_couleur = c;
    }
}

fn depuis_valorant(code: &str) -> Option<Viseur> {
    let mots: Vec<&str> = code.split(';').collect();
    let mut cles: HashMap<&str, &str> = HashMap::new();
    let mut section = "";
    let mut i = 1;
    while i < mots.len() {
        if ["P", "A", "S"].contains(&mots[i]) {
            section = mots[i];
            i += 1;
        } else {
            if section == "P" && i + 1 < mots.len() {
                cles.insert(mots[i], mots[i + 1]);
            }
            i += 2;
        }
    }
    let nombre = |c: &str, defaut: f32| cles.get(c).and_then(|x| x.parse::<f32>().ok()).unwrap_or(defaut);
    let entier = |c: &str, defaut: i32, bas: i32, haut: i32| (nombre(c, defaut as f32) as i32).clamp(bas, haut);
    let coul = match entier("c", 0, 0, 8) {
        1 => [0, 255, 0],
        2 => [127, 255, 0],
        3 => [223, 255, 0],
        4 => [255, 255, 0],
        5 => [0, 255, 255],
        6 => [255, 0, 255],
        7 => [255, 0, 0],
        8 => {
            let u = cles.get("u").copied().unwrap_or("FFFFFF");
            lire_couleur(&format!("#{}", u.get(..6).unwrap_or("FFFFFF"))).unwrap_or([255; 3])
        }
        _ => [255; 3],
    };
    let mut v = Viseur::default();
    v.toutes_couleurs(coul);
    v.contour = entier("h", 1, 0, 1) == 1;
    v.contour_taille = entier("t", 1, 1, 5);
    v.contour_opacite = ((nombre("o", 0.5) * 100.0) as i32).clamp(10, 100);
    v.point = entier("d", 0, 0, 1) == 1;
    v.point_taille = entier("z", 2, 1, 30);
    v.lignes = entier("0b", 1, 0, 1) == 1 && nombre("0l", 6.0) > 0.0 && nombre("0a", 0.8) > 0.0;
    v.epaisseur = entier("0t", 2, 1, 20);
    v.longueur = entier("0l", 6, 1, 60);
    v.ecart = entier("0o", 3, 0, 40);
    v.externes = entier("1b", 1, 0, 1) == 1 && nombre("1l", 2.0) > 0.0 && nombre("1a", 0.35) > 0.0;
    v.ext_epaisseur = entier("1t", 2, 1, 20);
    v.ext_longueur = entier("1l", 2, 1, 60);
    v.ext_ecart = entier("1o", 10, 0, 60);
    Some(v)
}

type Modele = (&'static str, fn(&mut Viseur));

const MODELES: &[Modele] = &[
    ("Croix classique", |_| {}),
    ("Petite croix", |v| { v.longueur = 3; v.ecart = 2; }),
    ("Micro croix", |v| { v.longueur = 2; v.ecart = 1; }),
    ("Croix pleine", |v| { v.longueur = 7; v.ecart = 0; }),
    ("Croix + point", |v| { v.longueur = 5; v.ecart = 4; v.point = true; }),
    ("Croix large", |v| { v.longueur = 10; v.ecart = 8; }),
    ("Croix épaisse", |v| { v.epaisseur = 4; v.ecart = 4; }),
    ("Croix fine", |v| { v.epaisseur = 1; v.longueur = 9; v.ecart = 4; }),
    ("Double croix", |v| { v.longueur = 5; v.externes = true; }),
    ("Double + point", |v| { v.longueur = 4; v.ecart = 4; v.externes = true; v.point = true; }),
    ("T", |v| v.haut = false),
    ("T + point", |v| { v.haut = false; v.ecart = 4; v.point = true; }),
    ("X", |v| { v.angle = 45; v.longueur = 8; v.lisse = true; }),
    ("X + point", |v| { v.angle = 45; v.longueur = 7; v.ecart = 5; v.point = true; v.lisse = true; }),
    ("Petit point", |v| { v.lignes = false; v.point = true; }),
    ("Point carré", |v| { v.lignes = false; v.point = true; v.point_taille = 4; }),
    ("Gros point", |v| { v.lignes = false; v.point = true; v.point_taille = 8; v.point_rond = true; v.lisse = true; }),
    ("Cercle", |v| { v.lignes = false; v.cercle = true; v.lisse = true; }),
    ("Cercle + point", |v| { v.lignes = false; v.cercle = true; v.point = true; v.lisse = true; }),
    ("Cercle + croix", |v| { v.cercle = true; v.cercle_rayon = 13; v.longueur = 5; v.ecart = 4; v.lisse = true; }),
    ("Lunette", |v| { v.cercle = true; v.cercle_rayon = 18; v.longueur = 14; v.ecart = 2; v.epaisseur = 1; v.lisse = true; }),
    ("Point rouge", |v| {
        v.lignes = false; v.point = true; v.point_taille = 6; v.point_rond = true; v.lisse = true;
        v.contour = false; v.toutes_couleurs([255, 32, 32]);
    }),
    ("Holographique", |v| {
        v.lignes = false; v.externes = true; v.ext_longueur = 4; v.ext_ecart = 16; v.cercle = true;
        v.cercle_rayon = 16; v.point = true; v.lisse = true; v.contour = false; v.toutes_couleurs([255, 48, 48]);
    }),
    ("Horizontal", |v| { v.haut = false; v.bas = false; v.longueur = 8; v.ecart = 4; v.point = true; }),
    ("Chevron", |v| {
        v.angle = 45; v.haut = false; v.gauche = false; v.longueur = 10; v.ecart = 0; v.lisse = true;
    }),
    ("Bas seul", |v| {
        v.haut = false; v.gauche = false; v.droite = false; v.longueur = 10; v.point = true;
    }),
    ("Fusil à pompe", |v| {
        v.lignes = false; v.cercle = true; v.cercle_rayon = 22; v.point = true; v.point_taille = 4; v.lisse = true;
    }),
    ("Cyan précis", |v| { v.longueur = 4; v.ecart = 2; v.epaisseur = 1; v.toutes_couleurs([0, 255, 255]); }),
];

fn appliquer_modele(v: &mut Viseur, f: fn(&mut Viseur), garder_couleurs: bool) {
    let mut n = Viseur::default();
    f(&mut n);
    if garder_couleurs {
        n.couleur = v.couleur;
        n.ext_couleur = v.ext_couleur;
        n.point_couleur = v.point_couleur;
        n.cercle_couleur = v.cercle_couleur;
        n.contour_couleur = v.contour_couleur;
    }
    n.opacite = v.opacite;
    n.parite_auto = v.parite_auto;
    n.dx = v.dx;
    n.dy = v.dy;
    n.tir = v.tir;
    n.tir_ecart = v.tir_ecart;
    n.tir_couleur_active = v.tir_couleur_active;
    n.tir_couleur = v.tir_couleur;
    n.masquer_visee = v.masquer_visee;
    n.arc_en_ciel = v.arc_en_ciel;
    n.grille = v.grille;
    n.zoom = v.zoom;
    n.pixels = v.pixels.clone();
    *v = n;
}

// ===========================================================================
// Dessin
// ===========================================================================
struct Image {
    l: i32,
    h: i32,
    px: Vec<[u8; 4]>,
}

/// Ajoute le contour sous la forme. `forme` : couverture (0 a 1) et couleur.
fn composer(v: &Viseur, l: i32, h: i32, forme: &[(f32, [f32; 3])]) -> Image {
    let t = if v.contour { v.contour_taille } else { 0 };
    let limite = (t as f32 + 0.5) * (t as f32 + 0.5);
    let mut contour = vec![0f32; forme.len()];
    if t > 0 {
        for y in 0..h {
            for x in 0..l {
                let c = forme[(y * l + x) as usize].0;
                if c <= 0.0 {
                    continue;
                }
                for ay in -t..=t {
                    for ax in -t..=t {
                        let (a, b) = (x + ax, y + ay);
                        if a < 0 || b < 0 || a >= l || b >= h {
                            continue;
                        }
                        if v.lisse && (ax * ax + ay * ay) as f32 > limite {
                            continue;
                        }
                        let k = &mut contour[(b * l + a) as usize];
                        *k = k.max(c);
                    }
                }
            }
        }
    }
    let opac = v.contour_opacite as f32 / 100.0;
    let px = forme
        .iter()
        .zip(&contour)
        .map(|((c, coul), o)| {
            let reste = o * opac * (1.0 - c);
            let a = c + reste;
            if a <= 0.0 {
                return [0; 4];
            }
            let m = |i: usize| ((coul[i] * c + v.contour_couleur[i] as f32 * reste) / a).round() as u8;
            [m(0), m(1), m(2), (a * 255.0).round() as u8]
        })
        .collect();
    Image { l, h, px }
}

fn dessiner(v: &Viseur, zone: Zone, ouverture: f32) -> Image {
    let bord = if v.contour { v.contour_taille } else { 0 };
    if v.mode_pixels {
        let t = v.grille * v.zoom + 2 * bord;
        let mut forme = vec![(0f32, [0f32; 3]); (t * t) as usize];
        for ((x, y), c) in &v.pixels {
            for ay in 0..v.zoom {
                for ax in 0..v.zoom {
                    let i = (y * v.zoom + ay + bord) * t + x * v.zoom + ax + bord;
                    if let Some(p) = forme.get_mut(i as usize) {
                        *p = (1.0, c.map(|k| k as f32));
                    }
                }
            }
        }
        return composer(v, t, t, &forme);
    }

    let base = if v.lignes {
        v.epaisseur
    } else if v.externes {
        v.ext_epaisseur
    } else if v.point {
        v.point_taille
    } else {
        zone.l
    };
    let (par_x, par_y) = if v.parite_auto {
        (zone.l.rem_euclid(2), zone.h.rem_euclid(2))
    } else {
        (base % 2, base % 2)
    };
    let ajuste = |val: i32, par: i32| (if val % 2 == par { val } else { val + 1 }) as f32 / 2.0;

    let mut etendue = 1f32;
    if v.lignes {
        etendue = etendue.max((v.ecart + v.longueur) as f32 + ouverture + v.epaisseur as f32 / 2.0);
    }
    if v.externes {
        etendue = etendue.max((v.ext_ecart + v.ext_longueur) as f32 + ouverture + v.ext_epaisseur as f32 / 2.0);
    }
    if v.point {
        etendue = etendue.max(v.point_taille as f32 / 2.0 + 1.0);
    }
    if v.cercle {
        etendue = etendue.max(v.cercle_rayon as f32 + ouverture + v.cercle_epaisseur as f32 / 2.0);
    }
    let demi = etendue.ceil() as i32 + bord + 2;
    let (l, h) = (2 * demi + par_x, 2 * demi + par_y);

    let (sin, cos) = match v.angle {
        0 => (0.0, 1.0),
        90 => (1.0, 0.0),
        a => (a as f32).to_radians().sin_cos(),
    };
    let (sx, sy) = (par_x as f32 / 2.0, par_y as f32 / 2.0);

    // Une croix : demi-epaisseurs, debut et fin de chaque bras.
    let croix = |a: f32, b: f32, ecart: i32, longueur: i32, ep: i32| -> bool {
        let (ep_h, ep_v) = (ajuste(ep, par_y), ajuste(ep, par_x));
        let debut_x = if ecart == 0 && ouverture == 0.0 { -ep_v } else { ecart as f32 + ouverture + sx };
        let debut_y = if ecart == 0 && ouverture == 0.0 { -ep_h } else { ecart as f32 + ouverture + sy };
        let fin_x = (ecart + longueur) as f32 + ouverture + sx;
        let fin_y = (ecart + longueur) as f32 + ouverture + sy;
        let dans = |p: f32, debut: f32, fin: f32| p > debut && p <= fin;
        (b.abs() < ep_h && ((v.droite && dans(a, debut_x, fin_x)) || (v.gauche && dans(-a, debut_x, fin_x))))
            || (a.abs() < ep_v && ((v.bas && dans(b, debut_y, fin_y)) || (v.haut && dans(-b, debut_y, fin_y))))
    };
    let (pt_x, pt_y) = (ajuste(v.point_taille, par_x), ajuste(v.point_taille, par_y));
    let rayon = v.cercle_rayon as f32 + ouverture;
    let demi_c = v.cercle_epaisseur as f32 / 2.0;

    let couleur_en = |x: f32, y: f32| -> Option<Rgb> {
        if v.point {
            let dedans = if v.point_rond {
                (x / pt_x).powi(2) + (y / pt_y).powi(2) <= 1.0
            } else {
                x.abs() < pt_x && y.abs() < pt_y
            };
            if dedans {
                return Some(v.point_couleur);
            }
        }
        let (a, b) = (x * cos + y * sin, -x * sin + y * cos);
        if v.lignes && croix(a, b, v.ecart, v.longueur, v.epaisseur) {
            return Some(v.couleur);
        }
        if v.externes && croix(a, b, v.ext_ecart, v.ext_longueur, v.ext_epaisseur) {
            return Some(v.ext_couleur);
        }
        if v.cercle {
            let r = x.hypot(y);
            if r >= rayon - demi_c && r < rayon + demi_c {
                return Some(v.cercle_couleur);
            }
        }
        None
    };

    let n = if v.lisse { 4 } else { 1 };
    let mut forme = Vec::with_capacity((l * h) as usize);
    for j in 0..h {
        for i in 0..l {
            let (mut nb, mut somme) = (0, [0f32; 3]);
            for sj in 0..n {
                for si in 0..n {
                    let x = i as f32 + (si as f32 + 0.5) / n as f32 - l as f32 / 2.0;
                    let y = j as f32 + (sj as f32 + 0.5) / n as f32 - h as f32 / 2.0;
                    if let Some(c) = couleur_en(x, y) {
                        nb += 1;
                        for k in 0..3 {
                            somme[k] += c[k] as f32;
                        }
                    }
                }
            }
            if nb > 0 {
                forme.push((nb as f32 / (n * n) as f32, somme.map(|s| s / nb as f32)));
            } else {
                forme.push((0.0, [0.0; 3]));
            }
        }
    }
    composer(v, l, h, &forme)
}

fn teinte(t: f32) -> Rgb {
    let h = t.rem_euclid(1.0) * 6.0;
    let f = |n: f32| {
        let k = (n + h).rem_euclid(6.0);
        ((1.0 - k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0) as u8
    };
    [f(5.0), f(3.0), f(1.0)]
}

fn logo(t: i32) -> Image {
    let mut px = Vec::with_capacity((t * t) as usize);
    for j in 0..t {
        for i in 0..t {
            let (mut n, mut s) = (0u32, [0u32; 3]);
            for m in 0..4 {
                for k in 0..4 {
                    let x = (i as f32 + (k as f32 + 0.5) / 4.0) * 2.0 / t as f32 - 1.0;
                    let y = (j as f32 + (m as f32 + 0.5) / 4.0) * 2.0 / t as f32 - 1.0;
                    let r = x.hypot(y);
                    if r > 0.96 {
                        continue;
                    }
                    let (a, b) = (x.abs().min(y.abs()), x.abs().max(y.abs()));
                    let vert = r > 0.82 || r < 0.13 || (a < 0.09 && b > 0.27 && b < 0.65);
                    let c: Rgb = if vert { VERT } else { [21, 23, 29] };
                    n += 1;
                    for q in 0..3 {
                        s[q] += c[q] as u32;
                    }
                }
            }
            let d = n.max(1);
            px.push([(s[0] / d) as u8, (s[1] / d) as u8, (s[2] / d) as u8, (n * 255 / 16) as u8]);
        }
    }
    Image { l: t, h: t, px }
}

fn creer_icone_windows() -> H {
    let t = 32;
    let img = logo(t);
    let mut d: Vec<u8> = Vec::new();
    d.extend(40u32.to_le_bytes());
    d.extend(t.to_le_bytes());
    d.extend((2 * t).to_le_bytes());
    d.extend(1u16.to_le_bytes());
    d.extend(32u16.to_le_bytes());
    d.extend([0u8; 24]);
    for y in (0..t).rev() {
        for x in 0..t {
            let p = img.px[(y * t + x) as usize];
            d.extend([p[2], p[1], p[0], p[3]]);
        }
    }
    d.extend(vec![0u8; (t * t / 8) as usize]);
    unsafe { CreateIconFromResourceEx(d.as_ptr(), d.len() as u32, 1, 0x0003_0000, t, t, 0) }
}

// ===========================================================================
// Configuration
// ===========================================================================
const ACTIONS: [&str; 4] =
    ["Afficher / masquer", "Ouvrir / fermer l'éditeur", "Profil suivant", "Arrêter l'application"];
const CLES_TOUCHES: [&str; 4] = ["masquer", "editeur", "suivant", "arreter"];

fn lire_touche(s: &str) -> Option<(u32, u32)> {
    let (modif, f) = match s.rsplit_once('+') {
        Some(("Ctrl", f)) => (2, f),
        Some(("Maj", f)) => (4, f),
        Some(("Alt", f)) => (1, f),
        Some(_) => return None,
        None => (0, s),
    };
    let n: u32 = f.strip_prefix('F')?.parse().ok()?;
    (1..=11).contains(&n).then_some((modif, 0x6F + n))
}

#[derive(Clone, PartialEq)]
struct Config {
    profils: Vec<(String, Viseur)>,
    actif: usize,
    touches: [String; 4],
    ecran: usize,
    centre_jeu: bool,
    jeux: Vec<(String, String)>,
    seulement_jeux: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            profils: vec![("Mon viseur".into(), Viseur::default())],
            actif: 0,
            touches: ["F8", "F9", "Maj+F8", "Ctrl+F10"].map(String::from),
            ecran: 0,
            centre_jeu: false,
            jeux: Vec::new(),
            seulement_jeux: false,
        }
    }
}

fn dossier() -> PathBuf {
    PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("CrosshairFR")
}

fn fichier() -> PathBuf {
    dossier().join("reglages_v4.json")
}

fn date_fichier() -> Option<SystemTime> {
    std::fs::metadata(fichier()).and_then(|m| m.modified()).ok()
}

impl Config {
    fn lire(chemin: &PathBuf) -> Option<Self> {
        let texte = std::fs::read_to_string(chemin).ok()?;
        let j: Value = serde_json::from_str(&texte).ok()?;
        let mut c = Config::default();
        let profils: Vec<(String, Viseur)> =
            j.get("profils")?.as_object()?.iter().map(|(n, v)| (n.clone(), Viseur::lire(v))).collect();
        if profils.is_empty() {
            return None;
        }
        let actif = j.get("actif").and_then(Value::as_str).unwrap_or("");
        c.actif = profils.iter().position(|(n, _)| n == actif).unwrap_or(0);
        c.profils = profils;
        for (i, cle) in CLES_TOUCHES.iter().enumerate() {
            if let Some(t) = j.get("touches").and_then(|t| t.get(*cle)).and_then(Value::as_str) {
                if lire_touche(t).is_some() {
                    c.touches[i] = t.to_string();
                }
            }
        }
        c.ecran = j.get("ecran").and_then(Value::as_u64).unwrap_or(0) as usize;
        c.centre_jeu = j.get("centre").and_then(Value::as_str) == Some("jeu");
        c.seulement_jeux = j.get("seulement_jeux").and_then(Value::as_bool).unwrap_or(false);
        if let Some(jeux) = j.get("jeux").and_then(Value::as_object) {
            c.jeux = jeux
                .iter()
                .filter_map(|(e, p)| p.as_str().map(|p| (e.to_lowercase(), p.to_string())))
                .collect();
        }
        Some(c)
    }

    /// Reglages actuels, sinon les plus recents d'une ancienne version.
    fn charger() -> Self {
        if let Some(c) = Config::lire(&fichier()) {
            return c;
        }
        if fichier().exists() {
            let _ = std::fs::copy(fichier(), dossier().join("reglages_v4.json.abime"));
        }
        let mut anciens: Vec<(SystemTime, PathBuf)> = std::fs::read_dir(dossier())
            .map(|d| {
                d.flatten()
                    .filter(|e| e.path().extension().is_some_and(|x| x == "json") && e.path() != fichier())
                    .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
                    .collect()
            })
            .unwrap_or_default();
        anciens.sort();
        anciens.iter().rev().find_map(|(_, p)| Config::lire(p)).unwrap_or_default()
    }

    fn sauver(&self) -> std::io::Result<()> {
        let profils: Map<String, Value> = self.profils.iter().map(|(n, v)| (n.clone(), v.ecrire())).collect();
        let touches: Map<String, Value> =
            CLES_TOUCHES.iter().zip(&self.touches).map(|(c, t)| (c.to_string(), json!(t))).collect();
        let jeux: Map<String, Value> = self.jeux.iter().map(|(e, p)| (e.clone(), json!(p))).collect();
        let j = json!({
            "profils": profils,
            "actif": self.profils[self.actif].0,
            "touches": touches,
            "ecran": self.ecran,
            "centre": if self.centre_jeu { "jeu" } else { "ecran" },
            "jeux": jeux,
            "seulement_jeux": self.seulement_jeux,
        });
        std::fs::create_dir_all(dossier())?;
        let tmp = dossier().join(format!("reglages_v4.{}.tmp", std::process::id()));
        std::fs::write(&tmp, serde_json::to_string_pretty(&j).unwrap_or_default())?;
        std::fs::rename(&tmp, fichier())
    }

    fn zone_ecran(&self) -> Zone {
        let e = lister_ecrans();
        e[self.ecran.min(e.len() - 1)]
    }

    fn nom_libre(&self, voulu: &str) -> String {
        let voulu: String = voulu.trim().chars().take(40).collect();
        let base = if voulu.is_empty() { "Viseur".to_string() } else { voulu };
        let pris = |n: &str| self.profils.iter().any(|(p, _)| p == n);
        if !pris(&base) {
            return base;
        }
        (2..).map(|i| format!("{base} {i}")).find(|n| !pris(n)).unwrap_or(base)
    }
}

// ===========================================================================
// Overlay : le viseur seul, sans interface
// ===========================================================================
static MSG_BARRE: AtomicU32 = AtomicU32::new(0);

/// Renvoie les messages directs vers la file, pour tout traiter au meme endroit.
unsafe extern "system" fn procedure(h: H, m: u32, w: usize, l: isize) -> isize {
    if m == M_TRAY {
        PostMessageW(h, M_TRAY_CLIC, 0, l);
        return 0;
    }
    if m == 0x007E {
        PostMessageW(h, M_ECRAN, 0, 0);
        return 0;
    }
    if m != 0 && m == MSG_BARRE.load(Ordering::Relaxed) {
        PostMessageW(h, M_TRAY_REFAIRE, 0, 0);
        return 0;
    }
    if m == 0x0010 {
        PostMessageW(h, M_STOP, 0, 0);
        return 0;
    }
    DefWindowProcW(h, m, w, l)
}

struct Overlay {
    hwnd: H,
    icone: H,
    cfg: Config,
    zone: Zone,
    visible: bool,
    montre: bool,
    ouverture: f32,
    dernier: Option<(usize, i32, bool, i32)>,
    avant_plan: H,
    exe: String,
    moi: String,
    anime: bool,
    debut: Instant,
    test: Option<Instant>,
}

impl Overlay {
    fn est_nous(&self) -> bool {
        self.exe == self.moi
    }

    fn profil_effectif(&self) -> Option<usize> {
        if self.est_nous() {
            return Some(self.cfg.actif);
        }
        if let Some((_, p)) = self.cfg.jeux.iter().find(|(e, _)| *e == self.exe) {
            return Some(self.cfg.profils.iter().position(|(n, _)| n == p).unwrap_or(self.cfg.actif));
        }
        if self.cfg.seulement_jeux {
            None
        } else {
            Some(self.cfg.actif)
        }
    }

    fn calculer_zone(&self) -> Zone {
        if self.cfg.centre_jeu {
            if self.est_nous() {
                return self.zone;
            }
            return zone_fenetre(self.avant_plan).unwrap_or(self.zone);
        }
        self.cfg.zone_ecran()
    }

    fn montrer(&mut self, oui: bool) {
        if self.montre != oui {
            self.montre = oui;
            unsafe { ShowWindow(self.hwnd, if oui { 8 } else { 0 }) };
        }
    }

    fn rafraichir(&mut self, force: bool) {
        let idx = if self.visible || self.test.is_some() { self.profil_effectif() } else { None };
        let idx = if self.test.is_some() { Some(idx.unwrap_or(self.cfg.actif)) } else { idx };
        let Some(idx) = idx else {
            self.montrer(false);
            self.animer(false);
            self.dernier = None;
            return;
        };
        let v = &self.cfg.profils[idx].1;
        let anime = v.masquer_visee || v.tir_couleur_active || v.arc_en_ciel || (v.tir && !v.mode_pixels);
        let (clic, visee) = unsafe { (GetAsyncKeyState(1) < 0, GetAsyncKeyState(2) < 0) };
        let nous = self.est_nous();
        if v.masquer_visee && visee && !nous && self.test.is_none() {
            self.montrer(false);
            self.animer(true);
            self.dernier = None;
            return;
        }
        let cible = if v.tir && clic && !v.mode_pixels { v.tir_ecart as f32 } else { 0.0 };
        self.ouverture += (cible - self.ouverture) * 0.4;
        if (cible - self.ouverture).abs() < 0.3 {
            self.ouverture = cible;
        }
        // En mode net, on avance par pixels entiers.
        let ouverture = if v.lisse { (self.ouverture * 4.0).round() / 4.0 } else { self.ouverture.round() };
        let rouge = v.tir_couleur_active && clic;
        let phase = if v.arc_en_ciel { (self.debut.elapsed().as_millis() / 50 % 80) as i32 } else { 0 };
        let cle = (idx, (ouverture * 4.0) as i32, rouge, phase);
        if force || self.dernier != Some(cle) {
            let mut w = v.clone();
            if w.arc_en_ciel {
                w.toutes_couleurs(teinte(phase as f32 / 80.0));
            }
            if rouge {
                let c = w.tir_couleur;
                w.toutes_couleurs(c);
                w.pixels.values_mut().for_each(|p| *p = c);
            }
            let img = dessiner(&w, self.zone, ouverture);
            self.publier(&img, w.dx, w.dy, w.opacite);
            self.dernier = Some(cle);
        }
        self.montrer(true);
        self.animer(anime);
    }

    fn animer(&mut self, oui: bool) {
        if self.anime != oui {
            self.anime = oui;
            unsafe {
                if oui {
                    SetTimer(self.hwnd, 2, 16, 0);
                } else {
                    KillTimer(self.hwnd, 2);
                }
            }
        }
    }

    fn publier(&self, img: &Image, dx: i32, dy: i32, opacite: i32) {
        let z = self.zone;
        let x = (z.l - img.l).div_euclid(2) + dx;
        let y = (z.h - img.h).div_euclid(2) + dy;
        let alpha = (opacite * 255 / 100) as u8;
        if self.test.is_none() {
            self.envoyer(img, z.x + x, z.y + y, alpha);
            return;
        }
        // Test du centrage : lignes bleues sur toute la zone, viseur par-dessus.
        let mut g = Image { l: z.l, h: z.h, px: vec![[0; 4]; (z.l * z.h) as usize] };
        let (ex, ey) = (2 - z.l % 2, 2 - z.h % 2);
        let (cx, cy) = ((z.l - ex) / 2, (z.h - ey) / 2);
        for j in 0..z.h {
            for i in cx..cx + ex {
                g.px[(j * z.l + i) as usize] = [32, 144, 255, 170];
            }
        }
        for j in cy..cy + ey {
            for i in 0..z.l {
                g.px[(j * z.l + i) as usize] = [32, 144, 255, 170];
            }
        }
        for j in 0..img.h {
            for i in 0..img.l {
                let p = img.px[(j * img.l + i) as usize];
                let (a, b) = (x + i, y + j);
                if p[3] > 0 && a >= 0 && b >= 0 && a < z.l && b < z.h {
                    g.px[(b * z.l + a) as usize] = p;
                }
            }
        }
        self.envoyer(&g, z.x, z.y, 255);
    }

    fn envoyer(&self, img: &Image, x: i32, y: i32, alpha: u8) {
        let info = BitmapInfo {
            taille: 40, largeur: img.l, hauteur: -img.h, plans: 1, bits: 32, ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(0);
            let mut bits: *mut u8 = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
            if bmp != 0 && !bits.is_null() {
                let cible = std::slice::from_raw_parts_mut(bits, img.px.len() * 4);
                for (c, p) in cible.chunks_exact_mut(4).zip(&img.px) {
                    let a = p[3] as u32;
                    let m = |k: u8| ((k as u32 * a + 127) / 255) as u8;
                    c.copy_from_slice(&[m(p[2]), m(p[1]), m(p[0]), p[3]]);
                }
                let ancien = SelectObject(dc, bmp);
                let pos = Point { x, y };
                let taille = Point { x: img.l, y: img.h };
                let origine = Point::default();
                let blend = Blend { operation: 0, drapeaux: 0, alpha, format: 1 };
                UpdateLayeredWindow(self.hwnd, 0, &pos, &taille, dc, &origine, 0, &blend, 2);
                SelectObject(dc, ancien);
            }
            if bmp != 0 {
                DeleteObject(bmp);
            }
            DeleteDC(dc);
        }
    }

    /// Verification legere, deux fois par seconde.
    fn verifier(&mut self) {
        let mut force = false;
        let h = unsafe { GetForegroundWindow() };
        if h != 0 && h != self.avant_plan {
            self.avant_plan = h;
            let exe = exe_de(h);
            if exe != self.exe {
                self.exe = exe;
                force = true;
            }
        }
        if self.test.is_some_and(|t| t.elapsed() > Duration::from_secs(8)) {
            self.test = None;
            force = true;
        }
        let z = self.calculer_zone();
        if z != self.zone {
            self.zone = z;
            force = true;
        }
        if force {
            self.rafraichir(true);
        }
        if self.montre {
            unsafe { SetWindowPos(self.hwnd, -1, 0, 0, 0, 0, 0x1 | 0x2 | 0x10) };
        }
    }

    fn barre(&self, action: u32, message: Option<&str>) {
        let mut n: NotifyIcon = unsafe { std::mem::zeroed() };
        n.taille = std::mem::size_of::<NotifyIcon>() as u32;
        n.hwnd = self.hwnd;
        n.id = 1;
        n.drapeaux = 1 | 2 | 4;
        n.message = M_TRAY;
        n.icone = self.icone;
        copier_large(&mut n.bulle, "CrosshairFR");
        if let Some(m) = message {
            n.drapeaux |= 0x10;
            n.drapeaux_info = 2;
            copier_large(&mut n.titre_info, "CrosshairFR");
            copier_large(&mut n.info, m);
        }
        unsafe { Shell_NotifyIconW(action, &n) };
    }

    fn enregistrer_touches(&self) {
        let mut echecs = Vec::new();
        for i in 0..4 {
            unsafe { UnregisterHotKey(self.hwnd, i + 1) };
        }
        for (i, t) in self.cfg.touches.iter().enumerate() {
            if let Some((modif, vk)) = lire_touche(t) {
                if unsafe { RegisterHotKey(self.hwnd, i as i32 + 1, modif | 0x4000, vk) } == 0 {
                    echecs.push(t.clone());
                }
            }
        }
        if !echecs.is_empty() {
            let m = format!("Touche déjà utilisée par un autre logiciel : {}", echecs.join(", "));
            self.barre(1, Some(&m));
        }
    }

    fn recharger(&mut self) {
        if let Some(c) = Config::lire(&fichier()) {
            let touches = c.touches != self.cfg.touches;
            self.cfg = c;
            if touches {
                self.enregistrer_touches();
            }
            self.zone = self.calculer_zone();
            self.rafraichir(true);
        }
    }

    fn choisir_profil(&mut self, i: usize) {
        self.cfg.actif = i % self.cfg.profils.len();
        let _ = self.cfg.sauver();
        self.rafraichir(true);
    }

    fn ouvrir_editeur(&self) {
        let h = fenetre_editeur();
        if h != 0 {
            unsafe {
                ShowWindow(h, 9);
                SetForegroundWindow(h);
            }
        } else if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).arg("--editeur").spawn();
        }
    }

    /// Renvoie false s'il faut arreter l'application.
    fn action(&mut self, n: usize) -> bool {
        match n {
            0 => {
                self.visible = !self.visible;
                self.rafraichir(true);
            }
            1 => {
                let h = fenetre_editeur();
                if h != 0 {
                    unsafe { PostMessageW(h, 0x0010, 0, 0) };
                } else {
                    self.ouvrir_editeur();
                }
            }
            2 => self.choisir_profil(self.cfg.actif + 1),
            _ => return false,
        }
        true
    }

    fn menu(&mut self) -> bool {
        let choix = unsafe {
            let m = CreatePopupMenu();
            let ajouter = |dr: u32, id: usize, t: &str| AppendMenuW(m, dr, id, large(t).as_ptr());
            ajouter(0, 1, "Ouvrir l'éditeur");
            ajouter(0, 2, if self.visible { "Masquer le viseur" } else { "Afficher le viseur" });
            ajouter(0x800, 0, "");
            for (i, (nom, _)) in self.cfg.profils.iter().enumerate() {
                ajouter(if i == self.cfg.actif { 8 } else { 0 }, 100 + i, &nom.replace('&', "&&"));
            }
            ajouter(0x800, 0, "");
            ajouter(0, 3, "Arrêter CrosshairFR");
            let mut p = Point::default();
            GetCursorPos(&mut p);
            SetForegroundWindow(self.hwnd);
            let c = TrackPopupMenu(m, 0x100 | 0x2, p.x, p.y, 0, self.hwnd, std::ptr::null());
            DestroyMenu(m);
            c
        };
        match choix {
            1 => self.ouvrir_editeur(),
            2 => return self.action(0),
            3 => return false,
            c if c >= 100 => self.choisir_profil(c as usize - 100),
            _ => {}
        }
        true
    }

    /// Renvoie None si le message ne nous concerne pas, Some(false) pour arreter.
    fn traiter(&mut self, m: &Msg) -> Option<bool> {
        match m.message {
            0x0312 => return Some(self.action(m.wparam.saturating_sub(1))),
            0x0113 if m.wparam == 1 => self.verifier(),
            0x0113 if m.wparam == 2 => self.rafraichir(false),
            M_RECHARGER => self.recharger(),
            M_STOP => return Some(false),
            M_ECRAN => {
                self.zone = self.calculer_zone();
                self.rafraichir(true);
            }
            M_OUVRIR => self.ouvrir_editeur(),
            M_BASCULER => return Some(self.action(0)),
            M_TEST => {
                self.test = Some(Instant::now());
                self.rafraichir(true);
            }
            M_TRAY_CLIC => match m.lparam as u32 & 0xFFFF {
                0x0202 => self.ouvrir_editeur(),
                0x0205 => return Some(self.menu()),
                _ => {}
            },
            M_TRAY_REFAIRE => self.barre(0, None),
            _ => return None,
        }
        Some(true)
    }
}

fn lancer_overlay() {
    let premier = !fichier().exists();
    let cfg = Config::charger();
    if premier {
        let _ = cfg.sauver();
    }
    unsafe {
        SetProcessDpiAwarenessContext(-4);
        let inst = GetModuleHandleW(std::ptr::null());
        let nom = large(CLASSE);
        let classe = WndClass {
            style: 0,
            procedure: Some(procedure),
            extra_classe: 0,
            extra_fenetre: 0,
            instance: inst,
            icone: 0,
            curseur: 0,
            fond: 0,
            menu: std::ptr::null(),
            nom: nom.as_ptr(),
        };
        RegisterClassW(&classe);
        MSG_BARRE.store(RegisterWindowMessageW(large("TaskbarCreated").as_ptr()), Ordering::Relaxed);
        // LAYERED | TRANSPARENT | TOOLWINDOW | NOACTIVATE | TOPMOST
        let hwnd = CreateWindowExW(
            0x80000 | 0x20 | 0x80 | 0x0800_0000 | 0x8, nom.as_ptr(), nom.as_ptr(), 0x8000_0000, 0, 0, 1, 1,
            0, 0, inst, std::ptr::null(),
        );
        if hwnd == 0 {
            return;
        }
        let zone = cfg.zone_ecran();
        let mut o = Overlay {
            hwnd,
            icone: creer_icone_windows(),
            cfg,
            zone,
            visible: true,
            montre: false,
            ouverture: 0.0,
            dernier: None,
            avant_plan: 0,
            exe: String::new(),
            moi: mon_exe(),
            anime: false,
            debut: Instant::now(),
            test: None,
        };
        o.barre(0, None);
        o.enregistrer_touches();
        o.rafraichir(true);
        SetTimer(hwnd, 1, 500, 0);
        if premier {
            o.ouvrir_editeur();
        }
        let mut m: Msg = std::mem::zeroed();
        while GetMessageW(&mut m, 0, 0, 0) > 0 {
            match o.traiter(&m) {
                Some(true) => {}
                Some(false) => break,
                None => {
                    TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
        }
        o.barre(2, None);
        let e = fenetre_editeur();
        if e != 0 {
            PostMessageW(e, 0x0010, 0, 0);
        }
        DestroyWindow(hwnd);
    }
}

// ===========================================================================
// Editeur
// ===========================================================================
const FOND: Color32 = Color32::from_rgb(15, 17, 22);
const MENU: Color32 = Color32::from_rgb(20, 22, 29);
const CARTE: Color32 = Color32::from_rgb(27, 30, 39);
const CHAMP: Color32 = Color32::from_rgb(41, 45, 58);
const TEXTE: Color32 = Color32::from_rgb(232, 234, 240);
const DISCRET: Color32 = Color32::from_rgb(148, 154, 170);
const ACCENT: Color32 = Color32::from_rgb(24, 170, 100);
const ROUGE: Color32 = Color32::from_rgb(190, 45, 58);

const PALETTE: [Rgb; 10] = [
    VERT, [0, 255, 255], [255, 32, 32], [255, 0, 255], [255, 255, 0], [255, 136, 0], [64, 128, 255],
    [255, 105, 180], [255, 255, 255], [0, 0, 0],
];
const FONDS: [(&str, Color32); 4] = [
    ("Sombre", Color32::from_rgb(32, 36, 44)),
    ("Clair", Color32::from_rgb(201, 206, 214)),
    ("Herbe", Color32::from_rgb(79, 112, 64)),
    ("Sable", Color32::from_rgb(185, 156, 107)),
];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Modeles,
    Reglages,
    Pixels,
    Effets,
    Position,
    Profils,
    Jeux,
    Options,
}

const PAGES: [(Page, &str, &str); 8] = [
    (Page::Modeles, "Modèles", "Choisis un point de départ en un clic"),
    (Page::Reglages, "Réglages", "Ajuste chaque élément du viseur"),
    (Page::Pixels, "Pixels", "Dessine ton viseur pixel par pixel"),
    (Page::Effets, "Effets", "Réactions au tir et à la visée"),
    (Page::Position, "Position", "Écran, décalage et précision du centrage"),
    (Page::Profils, "Profils", "Enregistre et partage tes viseurs"),
    (Page::Jeux, "Jeux", "Un viseur différent pour chaque jeu"),
    (Page::Options, "Options", "Raccourcis et démarrage"),
];

#[derive(Clone, Copy, PartialEq)]
enum Outil {
    Crayon,
    Gomme,
    Pipette,
    Remplir,
}

fn carte(ui: &mut Ui, titre: &str, f: impl FnOnce(&mut Ui)) {
    egui::Frame::none().fill(CARTE).rounding(10.0).inner_margin(14.0).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(titre).size(15.0).strong().color(TEXTE));
        ui.add_space(6.0);
        f(ui);
    });
    ui.add_space(10.0);
}

fn aide(ui: &mut Ui, t: &str) {
    ui.label(RichText::new(t).color(DISCRET).size(12.5));
}

fn interrupteur(ui: &mut Ui, on: &mut bool, texte: &str) {
    ui.horizontal(|ui| {
        let (r, rep) = ui.allocate_exact_size(vec2(36.0, 20.0), Sense::click());
        if rep.clicked() {
            *on = !*on;
        }
        let t = ui.ctx().animate_bool(rep.id, *on);
        ui.painter().rect_filled(r, 10.0, if *on { ACCENT } else { CHAMP });
        let x = r.left() + 10.0 + t * 16.0;
        ui.painter().circle_filled(pos2(x, r.center().y), 7.0, Color32::WHITE);
        if ui.add(egui::Label::new(texte).sense(Sense::click())).clicked() {
            *on = !*on;
        }
    });
}

fn curseur(ui: &mut Ui, texte: &str, val: &mut i32, bas: i32, haut: i32) {
    ui.add(egui::Slider::new(val, bas..=haut).text(texte));
}

fn choix_couleur(ui: &mut Ui, c: &mut Rgb) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for p in PALETTE {
            let (r, rep) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
            ui.painter().rect_filled(r, 5.0, Color32::from_rgb(p[0], p[1], p[2]));
            let trait_ = if *c == p { Stroke::new(2.0, Color32::WHITE) } else { Stroke::new(1.0, CHAMP) };
            ui.painter().rect_stroke(r, 5.0, trait_);
            if rep.clicked() {
                *c = p;
            }
        }
        ui.color_edit_button_srgb(c).on_hover_text("Autre couleur");
    });
}

fn bouton(ui: &mut Ui, texte: &str, fond: Color32) -> bool {
    ui.add(egui::Button::new(RichText::new(texte).color(Color32::WHITE)).fill(fond)).clicked()
}

fn texture(ctx: &egui::Context, nom: &str, img: &Image) -> egui::TextureHandle {
    let octets: Vec<u8> = img.px.iter().flatten().copied().collect();
    let c = egui::ColorImage::from_rgba_unmultiplied([img.l as usize, img.h as usize], &octets);
    ctx.load_texture(nom, c, egui::TextureOptions::NEAREST)
}

fn peindre_image(ui: &Ui, zone: egui::Rect, t: &egui::TextureHandle, max: f32) {
    let s = t.size_vec2();
    let k = (zone.width() / s.x).min(zone.height() / s.y);
    let k = if k >= 1.0 { k.floor().min(max) } else { k };
    let r = egui::Rect::from_center_size(zone.center().round(), s * k);
    let uv = egui::Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter().with_clip_rect(zone).image(t.id(), r, uv, Color32::WHITE);
}

/// Vignette cliquable avec un viseur et son nom.
fn vignette(ui: &mut Ui, t: &egui::TextureHandle, nom: &str, choisi: bool) -> bool {
    let (r, rep) = ui.allocate_exact_size(vec2(112.0, 104.0), Sense::click());
    ui.painter().rect_filled(r, 8.0, if rep.hovered() { CHAMP } else { CARTE });
    if choisi {
        ui.painter().rect_stroke(r, 8.0, Stroke::new(2.0, ACCENT));
    }
    let haut = egui::Rect::from_min_size(r.min + vec2(8.0, 8.0), vec2(96.0, 66.0));
    peindre_image(ui, haut, t, 3.0);
    let court: String = if nom.chars().count() > 16 {
        nom.chars().take(15).chain("…".chars()).collect()
    } else {
        nom.to_string()
    };
    ui.painter().text(
        pos2(r.center().x, r.bottom() - 14.0), egui::Align2::CENTER_CENTER, court,
        egui::FontId::proportional(12.0), TEXTE,
    );
    rep.clicked()
}

struct Editeur {
    cfg: Config,
    sauve: Config,
    date: Option<SystemTime>,
    derniere_sauvegarde: Instant,
    derniere_lecture: Instant,
    page: Page,
    message: String,
    ecrans: Vec<Zone>,
    fond: usize,
    modeles: Vec<egui::TextureHandle>,
    vignettes: HashMap<String, (Viseur, egui::TextureHandle)>,
    apercu: Option<(Viseur, Zone, egui::TextureHandle)>,
    // historique
    reference: (String, Viseur),
    passe: Vec<Viseur>,
    futur: Vec<Viseur>,
    // saisies
    garder_couleurs: bool,
    outil: Outil,
    pinceau: Rgb,
    sym_h: bool,
    sym_v: bool,
    derniere_case: Option<(i32, i32)>,
    grille_voulue: i32,
    nom: String,
    code: String,
    confirmer: bool,
    exe: String,
    programmes: Vec<String>,
    demarrage: bool,
}

impl Editeur {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        appliquer_style(ctx);
        let cfg = Config::charger();
        let ecran = Zone { x: 0, y: 0, l: 1920, h: 1080 };
        let modeles = MODELES
            .iter()
            .map(|(nom, f)| {
                let mut v = Viseur::default();
                f(&mut v);
                texture(ctx, nom, &dessiner(&v, ecran, 0.0))
            })
            .collect();
        let reference = cfg.profils[cfg.actif].clone();
        Editeur {
            sauve: cfg.clone(),
            date: date_fichier(),
            derniere_sauvegarde: Instant::now(),
            derniere_lecture: Instant::now(),
            page: Page::Modeles,
            message: "Tes changements sont enregistrés automatiquement.".into(),
            ecrans: lister_ecrans(),
            fond: 0,
            modeles,
            vignettes: HashMap::new(),
            apercu: None,
            passe: Vec::new(),
            futur: Vec::new(),
            garder_couleurs: true,
            outil: Outil::Crayon,
            pinceau: reference.1.couleur,
            sym_h: false,
            sym_v: false,
            derniere_case: None,
            grille_voulue: reference.1.grille,
            nom: String::new(),
            code: String::new(),
            confirmer: false,
            exe: String::new(),
            programmes: Vec::new(),
            demarrage: demarrage_actif(),
            reference,
            cfg,
        }
    }

    fn v(&self) -> &Viseur {
        &self.cfg.profils[self.cfg.actif].1
    }

    fn zone(&self) -> Zone {
        self.ecrans[self.cfg.ecran.min(self.ecrans.len() - 1)]
    }

    fn annuler(&mut self) {
        if let Some(v) = self.passe.pop() {
            self.futur.push(self.v().clone());
            self.reference.1 = v.clone();
            self.grille_voulue = v.grille;
            self.cfg.profils[self.cfg.actif].1 = v;
        }
    }

    fn retablir(&mut self) {
        if let Some(v) = self.futur.pop() {
            self.passe.push(self.v().clone());
            self.reference.1 = v.clone();
            self.grille_voulue = v.grille;
            self.cfg.profils[self.cfg.actif].1 = v;
        }
    }

    /// Historique, sauvegarde et synchronisation avec le viseur.
    fn synchroniser(&mut self, ctx: &egui::Context) {
        let appuye = ctx.input(|i| i.pointer.any_down());
        let (nom, v) = self.cfg.profils[self.cfg.actif].clone();
        if nom != self.reference.0 {
            self.grille_voulue = v.grille;
            self.reference = (nom, v);
            self.passe.clear();
            self.futur.clear();
        } else if v != self.reference.1 && !appuye {
            let avant = std::mem::replace(&mut self.reference.1, v);
            self.passe.push(avant);
            self.futur.clear();
            if self.passe.len() > 100 {
                self.passe.remove(0);
            }
        }

        let fermeture = ctx.input(|i| i.viewport().close_requested());
        if self.cfg != self.sauve {
            if fermeture || self.derniere_sauvegarde.elapsed() > Duration::from_millis(80) {
                self.derniere_sauvegarde = Instant::now();
                match self.cfg.sauver() {
                    Ok(()) => {
                        self.sauve = self.cfg.clone();
                        self.date = date_fichier();
                        prevenir_overlay(M_RECHARGER);
                    }
                    Err(e) => self.message = format!("Sauvegarde impossible : {e}"),
                }
            }
            ctx.request_repaint_after(Duration::from_millis(90));
        } else if self.derniere_lecture.elapsed() > Duration::from_millis(700) {
            // Le profil a pu etre change par un raccourci clavier.
            self.derniere_lecture = Instant::now();
            self.ecrans = lister_ecrans();
            let d = date_fichier();
            if d != self.date {
                if let Some(c) = Config::lire(&fichier()) {
                    self.date = d;
                    self.sauve = c.clone();
                    self.cfg = c;
                }
            }
        }
        ctx.request_repaint_after(Duration::from_millis(800));
    }

    // --- pages ---
    fn page_modeles(&mut self, ui: &mut Ui, v: &mut Viseur) {
        interrupteur(ui, &mut self.garder_couleurs, "Garder mes couleurs");
        aide(ui, "Ta position, tes effets et ton dessin pixel sont conservés. Ctrl+Z pour revenir en arrière.");
        ui.add_space(8.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (i, (nom, f)) in MODELES.iter().enumerate() {
                if vignette(ui, &self.modeles[i], nom, false) {
                    appliquer_modele(v, *f, self.garder_couleurs);
                }
            }
        });
    }

    fn page_reglages(&mut self, ui: &mut Ui, v: &mut Viseur) {
        if v.mode_pixels {
            carte(ui, "Dessin pixel actif", |ui| {
                aide(ui, "Les lignes, le point et le cercle ne s'affichent qu'en mode Formes.");
                if bouton(ui, "Passer en mode Formes", ACCENT) {
                    v.mode_pixels = false;
                }
            });
        }
        ui.columns(2, |c| {
            carte(&mut c[0], "Lignes", |ui| {
                interrupteur(ui, &mut v.lignes, "Activer");
                curseur(ui, "Longueur", &mut v.longueur, 1, 60);
                curseur(ui, "Épaisseur", &mut v.epaisseur, 1, 20);
                curseur(ui, "Écart", &mut v.ecart, 0, 40);
                curseur(ui, "Rotation", &mut v.angle, 0, 90);
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut v.haut, "Haut");
                    ui.checkbox(&mut v.bas, "Bas");
                    ui.checkbox(&mut v.gauche, "Gauche");
                    ui.checkbox(&mut v.droite, "Droite");
                });
                choix_couleur(ui, &mut v.couleur);
            });
            carte(&mut c[0], "Lignes extérieures", |ui| {
                interrupteur(ui, &mut v.externes, "Activer");
                curseur(ui, "Longueur", &mut v.ext_longueur, 1, 60);
                curseur(ui, "Épaisseur", &mut v.ext_epaisseur, 1, 20);
                curseur(ui, "Écart", &mut v.ext_ecart, 0, 60);
                choix_couleur(ui, &mut v.ext_couleur);
            });
            carte(&mut c[0], "Général", |ui| {
                curseur(ui, "Opacité %", &mut v.opacite, 10, 100);
                interrupteur(ui, &mut v.lisse, "Bords lissés");
                aide(ui, "Conseillé pour les cercles et les viseurs inclinés.");
            });
            carte(&mut c[1], "Point central", |ui| {
                interrupteur(ui, &mut v.point, "Activer");
                interrupteur(ui, &mut v.point_rond, "Rond");
                curseur(ui, "Taille", &mut v.point_taille, 1, 30);
                choix_couleur(ui, &mut v.point_couleur);
            });
            carte(&mut c[1], "Cercle", |ui| {
                interrupteur(ui, &mut v.cercle, "Activer");
                curseur(ui, "Rayon", &mut v.cercle_rayon, 2, 60);
                curseur(ui, "Épaisseur", &mut v.cercle_epaisseur, 1, 15);
                choix_couleur(ui, &mut v.cercle_couleur);
            });
            carte(&mut c[1], "Contour", |ui| {
                interrupteur(ui, &mut v.contour, "Activer");
                curseur(ui, "Épaisseur", &mut v.contour_taille, 1, 5);
                curseur(ui, "Opacité %", &mut v.contour_opacite, 10, 100);
                choix_couleur(ui, &mut v.contour_couleur);
            });
            carte(&mut c[1], "Tout colorer", |ui| {
                aide(ui, "Même couleur pour les lignes, le point et le cercle.");
                let mut k = v.couleur;
                choix_couleur(ui, &mut k);
                if k != v.couleur {
                    v.toutes_couleurs(k);
                }
            });
        });
    }

    fn page_pixels(&mut self, ui: &mut Ui, v: &mut Viseur) {
        let zone = self.zone();
        carte(ui, "Outils", |ui| {
            ui.horizontal_wrapped(|ui| {
                for (o, nom) in [
                    (Outil::Crayon, "Crayon"),
                    (Outil::Gomme, "Gomme"),
                    (Outil::Pipette, "Pipette"),
                    (Outil::Remplir, "Remplir"),
                ] {
                    if bouton(ui, nom, if self.outil == o { ACCENT } else { CHAMP }) {
                        self.outil = o;
                    }
                }
                ui.separator();
                for (nom, dx, dy) in [("←", -1, 0), ("↑", 0, -1), ("↓", 0, 1), ("→", 1, 0)] {
                    if bouton(ui, nom, CHAMP) {
                        decaler(v, v.grille, dx, dy);
                    }
                }
                ui.separator();
                if bouton(ui, "Effacer tout", CHAMP) {
                    v.pixels.clear();
                }
                if bouton(ui, "Partir de mes formes", CHAMP) {
                    formes_vers_pixels(v, zone);
                    self.grille_voulue = v.grille;
                }
            });
            choix_couleur(ui, &mut self.pinceau);
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.sym_h, "Symétrie gauche/droite");
                ui.checkbox(&mut self.sym_v, "Symétrie haut/bas");
                ui.checkbox(&mut v.contour, "Contour");
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Grille");
                ui.add(egui::DragValue::new(&mut self.grille_voulue).range(5..=81));
                if bouton(ui, "Appliquer", CHAMP) && self.grille_voulue != v.grille {
                    let d = (self.grille_voulue - v.grille).div_euclid(2);
                    decaler(v, self.grille_voulue, d, d);
                }
                ui.add(egui::Slider::new(&mut v.zoom, 1..=4).text("Agrandissement"));
            });
            aide(ui, "Clic gauche : dessiner. Clic droit : effacer. Lignes rouges : le centre.");
        });

        let n = v.grille;
        let pas = (ui.available_width().min(520.0) / n as f32).floor().max(4.0);
        let (rep, peintre) = ui.allocate_painter(vec2(pas, pas) * n as f32, Sense::click_and_drag());
        let o = rep.rect.min;
        let (gauche, droit) = ui.input(|i| (i.pointer.primary_down(), i.pointer.secondary_down()));
        let sur = rep.is_pointer_button_down_on() && (gauche || droit);
        if let (true, Some(p)) = (sur, rep.interact_pointer_pos()) {
            let c = (((p.x - o.x) / pas).floor() as i32, ((p.y - o.y) / pas).floor() as i32);
            let debut = self.derniere_case.is_none();
            let avant = self.derniere_case.unwrap_or(c);
            self.derniere_case = Some(c);
            self.dessiner_vers(v, avant, c, droit && !gauche, debut);
        } else {
            self.derniere_case = None;
        }

        peintre.rect_filled(rep.rect, 0.0, FOND);
        for ((x, y), c) in &v.pixels {
            let r = egui::Rect::from_min_size(o + vec2(*x as f32, *y as f32) * pas, vec2(pas, pas));
            peintre.rect_filled(r, 0.0, Color32::from_rgb(c[0], c[1], c[2]));
        }
        let t = n as f32 * pas;
        let trait_ = Stroke::new(1.0, CHAMP);
        for i in 0..=n {
            let k = i as f32 * pas;
            peintre.line_segment([o + vec2(k, 0.0), o + vec2(k, t)], trait_);
            peintre.line_segment([o + vec2(0.0, k), o + vec2(t, k)], trait_);
        }
        let centre = Stroke::new(1.0, Color32::from_rgb(255, 64, 64));
        peintre.line_segment([o + vec2(t / 2.0, 0.0), o + vec2(t / 2.0, t)], centre);
        peintre.line_segment([o + vec2(0.0, t / 2.0), o + vec2(t, t / 2.0)], centre);
    }

    fn dessiner_vers(&mut self, v: &mut Viseur, a: (i32, i32), b: (i32, i32), effacer: bool, debut: bool) {
        let n = v.grille;
        let dedans = |p: (i32, i32)| (0..n).contains(&p.0) && (0..n).contains(&p.1);
        if !effacer && self.outil == Outil::Pipette {
            if let Some(c) = v.pixels.get(&b) {
                self.pinceau = *c;
            }
            return;
        }
        if !effacer && self.outil == Outil::Remplir {
            if debut && dedans(b) {
                v.mode_pixels = true;
                let ancienne = v.pixels.get(&b).copied();
                if ancienne == Some(self.pinceau) {
                    return;
                }
                let mut pile = vec![b];
                while let Some((x, y)) = pile.pop() {
                    if dedans((x, y)) && v.pixels.get(&(x, y)).copied() == ancienne {
                        v.pixels.insert((x, y), self.pinceau);
                        pile.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
                    }
                }
            }
            return;
        }
        v.mode_pixels = true;
        let pas = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=pas {
            let f = i as f32 / pas as f32;
            let x = a.0 + ((b.0 - a.0) as f32 * f).round() as i32;
            let y = a.1 + ((b.1 - a.1) as f32 * f).round() as i32;
            let mut points = vec![(x, y)];
            if self.sym_h {
                points.push((n - 1 - x, y));
            }
            if self.sym_v {
                points.push((x, n - 1 - y));
            }
            if self.sym_h && self.sym_v {
                points.push((n - 1 - x, n - 1 - y));
            }
            for p in points {
                if !dedans(p) {
                    continue;
                }
                if effacer || self.outil == Outil::Gomme {
                    v.pixels.remove(&p);
                } else {
                    v.pixels.insert(p, self.pinceau);
                }
            }
        }
    }

    fn page_effets(&mut self, ui: &mut Ui, v: &mut Viseur) {
        carte(ui, "Pendant le tir (clic gauche)", |ui| {
            interrupteur(ui, &mut v.tir, "Écarter le viseur");
            curseur(ui, "Ouverture", &mut v.tir_ecart, 1, 20);
            aide(ui, "Agit sur les lignes et le cercle, pas sur un dessin pixel.");
            ui.add_space(6.0);
            interrupteur(ui, &mut v.tir_couleur_active, "Changer de couleur");
            choix_couleur(ui, &mut v.tir_couleur);
        });
        carte(ui, "Pendant la visée (clic droit)", |ui| {
            interrupteur(ui, &mut v.masquer_visee, "Masquer le viseur");
        });
        carte(ui, "Animation", |ui| {
            interrupteur(ui, &mut v.arc_en_ciel, "Couleurs arc-en-ciel");
            aide(ui, "Agit sur les formes, pas sur un dessin pixel.");
        });
        aide(ui, "Sans effet actif, le viseur est dessiné une seule fois et ne consomme presque rien.");
    }

    fn page_position(&mut self, ui: &mut Ui, v: &mut Viseur) {
        carte(ui, "Centrer sur", |ui| {
            for (i, e) in self.ecrans.iter().enumerate() {
                let choisi = !self.cfg.centre_jeu && self.cfg.ecran.min(self.ecrans.len() - 1) == i;
                if ui.radio(choisi, format!("Écran {} ({}×{})", i + 1, e.l, e.h)).clicked() {
                    self.cfg.ecran = i;
                    self.cfg.centre_jeu = false;
                }
            }
            if ui.radio(self.cfg.centre_jeu, "Fenêtre du jeu (la fenêtre active)").clicked() {
                self.cfg.centre_jeu = true;
            }
        });
        carte(ui, "Décalage", |ui| {
            curseur(ui, "Horizontal", &mut v.dx, -500, 500);
            curseur(ui, "Vertical", &mut v.dy, -500, 500);
            ui.horizontal(|ui| {
                for (nom, dx, dy) in [("←", -1, 0), ("↑", 0, -1), ("↓", 0, 1), ("→", 1, 0)] {
                    if bouton(ui, nom, CHAMP) {
                        v.dx = (v.dx + dx).clamp(-500, 500);
                        v.dy = (v.dy + dy).clamp(-500, 500);
                    }
                }
                if bouton(ui, "Centre exact (0, 0)", CHAMP) {
                    v.dx = 0;
                    v.dy = 0;
                }
            });
        });
        let z = self.zone();
        carte(ui, "Précision", |ui| {
            interrupteur(ui, &mut v.parite_auto, "Ajuster les formes au centre exact");
            let img = dessiner(v, z, 0.0);
            let ok = (z.l - img.l) % 2 == 0 && (z.h - img.h) % 2 == 0;
            if ok {
                ui.colored_label(ACCENT, "Centrage exact au pixel près sur cet écran.");
            } else {
                ui.colored_label(Color32::from_rgb(255, 179, 71), "Décalage d'un demi-pixel.");
                if !v.mode_pixels {
                    aide(ui, "Active l'ajustement ci-dessus pour corriger.");
                } else if z.l % 2 != z.h % 2 || v.zoom % 2 == 0 || v.grille >= 81 {
                    aide(ui, "Correction impossible avec cette grille, cet agrandissement ou cet écran.");
                } else if bouton(ui, "Corriger la parité", ACCENT) {
                    corriger_parite(v);
                    self.grille_voulue = v.grille;
                }
            }
            ui.add_space(4.0);
            if bouton(ui, "Tester le centrage (8 s)", CHAMP) {
                prevenir_overlay(M_TEST);
            }
        });
    }

    fn page_profils(&mut self, ui: &mut Ui) {
        let zone = self.zone();
        let mut choisi = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (i, (nom, v)) in self.cfg.profils.iter().enumerate() {
                if self.vignettes.get(nom).map_or(true, |(w, _)| w != v) {
                    let t = texture(ui.ctx(), nom, &dessiner(v, zone, 0.0));
                    self.vignettes.insert(nom.clone(), (v.clone(), t));
                }
                if vignette(ui, &self.vignettes[nom].1, nom, i == self.cfg.actif) {
                    choisi = Some(i);
                }
            }
        });
        if let Some(i) = choisi {
            self.cfg.actif = i;
            self.confirmer = false;
        }
        ui.add_space(10.0);
        carte(ui, "Gérer", |ui| {
            ui.add(egui::TextEdit::singleline(&mut self.nom).hint_text("Nom du profil").desired_width(260.0));
            ui.horizontal_wrapped(|ui| {
                if bouton(ui, "Nouveau", ACCENT) {
                    self.ajouter(Viseur::default(), "Nouveau viseur");
                }
                if bouton(ui, "Dupliquer", CHAMP) {
                    let v = self.v().clone();
                    self.ajouter(v, "Copie");
                }
                if bouton(ui, "Renommer", CHAMP) {
                    self.renommer();
                }
                let texte = if self.confirmer { "Confirmer la suppression" } else { "Supprimer" };
                if bouton(ui, texte, if self.confirmer { ROUGE } else { CHAMP }) {
                    if self.cfg.profils.len() == 1 {
                        self.message = "Il faut garder au moins un profil.".into();
                    } else if self.confirmer {
                        self.cfg.profils.remove(self.cfg.actif);
                        self.cfg.actif = 0;
                        self.confirmer = false;
                        self.message = "Profil supprimé.".into();
                    } else {
                        self.confirmer = true;
                    }
                }
            });
        });
        carte(ui, "Partager", |ui| {
            if bouton(ui, "Copier le code de ce viseur", ACCENT) {
                let code = self.v().vers_code();
                ui.output_mut(|o| o.copied_text = code);
                self.message = "Code copié : colle-le avec Ctrl+V.".into();
            }
            ui.add_space(6.0);
            ui.add(
                egui::TextEdit::singleline(&mut self.code)
                    .hint_text("Colle ici un code CrosshairFR (CFR2-…) ou Valorant (0;P;…)")
                    .desired_width(f32::INFINITY),
            );
            if bouton(ui, "Importer", CHAMP) {
                match Viseur::depuis_code(&self.code) {
                    Some(v) => {
                        self.ajouter(v, "Viseur importé");
                        self.code.clear();
                    }
                    None => self.message = "Ce code n'est pas valide ou il est incomplet.".into(),
                }
            }
            aide(ui, "L'import Valorant est approximatif : retouche-le ensuite dans Réglages.");
        });
    }

    fn ajouter(&mut self, v: Viseur, defaut: &str) {
        let voulu = if self.nom.trim().is_empty() { defaut.to_string() } else { self.nom.clone() };
        let nom = self.cfg.nom_libre(&voulu);
        self.message = format!("Profil « {nom} » créé.");
        self.cfg.profils.push((nom, v));
        self.cfg.actif = self.cfg.profils.len() - 1;
        self.nom.clear();
        self.confirmer = false;
    }

    fn renommer(&mut self) {
        if self.nom.trim().is_empty() {
            self.message = "Écris d'abord le nouveau nom.".into();
            return;
        }
        let nouveau = self.cfg.nom_libre(&self.nom);
        let ancien = std::mem::replace(&mut self.cfg.profils[self.cfg.actif].0, nouveau.clone());
        for (_, p) in self.cfg.jeux.iter_mut() {
            if *p == ancien {
                *p = nouveau.clone();
            }
        }
        self.nom.clear();
        self.message = "Profil renommé.".into();
    }

    fn page_jeux(&mut self, ui: &mut Ui) {
        carte(ui, "Ajouter un jeu", |ui| {
            aide(ui, "Lance ton jeu, actualise la liste, puis choisis-le. Le bon viseur s'activera tout seul.");
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("programmes")
                    .selected_text(if self.exe.is_empty() { "Programmes ouverts" } else { self.exe.as_str() })
                    .width(230.0)
                    .show_ui(ui, |ui| {
                        for p in &self.programmes {
                            ui.selectable_value(&mut self.exe, p.clone(), p);
                        }
                    });
                if bouton(ui, "Actualiser", CHAMP) {
                    self.programmes = programmes_ouverts();
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.exe).hint_text("ou tape : jeu.exe").desired_width(230.0));
                if bouton(ui, "Ajouter", ACCENT) {
                    let e = self.exe.trim().to_lowercase();
                    if e.is_empty() {
                        self.message = "Choisis d'abord un programme.".into();
                    } else if self.cfg.jeux.iter().any(|(j, _)| *j == e) {
                        self.message = "Ce jeu est déjà dans la liste.".into();
                    } else {
                        let p = self.cfg.profils[self.cfg.actif].0.clone();
                        self.cfg.jeux.push((e, p));
                        self.exe.clear();
                    }
                }
            });
        });
        carte(ui, "Mes jeux", |ui| {
            if self.cfg.jeux.is_empty() {
                aide(ui, "Aucun jeu pour l'instant.");
            }
            let mut retirer = None;
            let noms: Vec<String> = self.cfg.profils.iter().map(|(n, _)| n.clone()).collect();
            for (i, (exe, profil)) in self.cfg.jeux.iter_mut().enumerate() {
                ui.horizontal_wrapped(|ui| {
                    egui::ComboBox::from_id_salt(("jeu", i)).selected_text(profil.as_str()).show_ui(ui, |ui| {
                        for n in &noms {
                            ui.selectable_value(profil, n.clone(), n);
                        }
                    });
                    if bouton(ui, "Retirer", CHAMP) {
                        retirer = Some(i);
                    }
                    ui.label(exe.as_str());
                });
            }
            if let Some(i) = retirer {
                self.cfg.jeux.remove(i);
            }
            ui.add_space(6.0);
            interrupteur(ui, &mut self.cfg.seulement_jeux, "Afficher le viseur seulement dans ces jeux");
        });
    }

    fn page_options(&mut self, ui: &mut Ui) {
        carte(ui, "Raccourcis clavier", |ui| {
            for i in 0..4 {
                ui.horizontal(|ui| {
                    let mut t = self.cfg.touches[i].clone();
                    egui::ComboBox::from_id_salt(("touche", i)).selected_text(t.clone()).show_ui(ui, |ui| {
                        for m in ["", "Ctrl+", "Maj+", "Alt+"] {
                            for f in 1..=11 {
                                let nom = format!("{m}F{f}");
                                if nom != "Alt+F4" {
                                    ui.selectable_value(&mut t, nom.clone(), nom);
                                }
                            }
                        }
                    });
                    ui.label(ACTIONS[i]);
                    if t != self.cfg.touches[i] {
                        if self.cfg.touches.contains(&t) {
                            self.message = format!("{t} est déjà utilisé pour une autre action.");
                        } else {
                            self.cfg.touches[i] = t;
                        }
                    }
                });
            }
        });
        carte(ui, "Démarrage", |ui| {
            let avant = self.demarrage;
            interrupteur(ui, &mut self.demarrage, "Lancer CrosshairFR avec Windows");
            if self.demarrage != avant && !regler_demarrage(self.demarrage) {
                self.demarrage = demarrage_actif();
                self.message = "Réglage du démarrage impossible.".into();
            }
        });
        carte(ui, "À savoir", |ui| {
            aide(ui, "Mets ton jeu en fenêtré ou en plein écran sans bordure. Certains anti-cheats et \
                      règlements interdisent les viseurs en overlay : vérifie les règles de ton jeu.");
        });
    }

    fn panneau_apercu(&mut self, ui: &mut Ui) {
        let z = self.zone();
        let v = self.v().clone();
        if self.apercu.as_ref().map_or(true, |(w, y, _)| *w != v || *y != z) {
            let t = texture(ui.ctx(), "apercu", &dessiner(&v, z, 0.0));
            self.apercu = Some((v.clone(), z, t));
        }
        ui.add_space(12.0);
        ui.label(RichText::new("Aperçu").size(15.0).strong());
        let (r, _) = ui.allocate_exact_size(vec2(230.0, 230.0), Sense::hover());
        ui.painter().rect_filled(r, 10.0, FONDS[self.fond].1);
        if let Some((_, _, t)) = &self.apercu {
            peindre_image(ui, r.shrink(8.0), t, 6.0);
        }
        ui.horizontal(|ui| {
            for (i, (nom, _)) in FONDS.iter().enumerate() {
                ui.selectable_value(&mut self.fond, i, *nom);
            }
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Type de viseur").strong());
        let actif = self.cfg.actif;
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.cfg.profils[actif].1.mode_pixels, false, "Formes");
            ui.selectable_value(&mut self.cfg.profils[actif].1.mode_pixels, true, "Dessin pixel");
        });
        ui.add_space(10.0);
        ui.label(RichText::new("Profil actif").strong());
        egui::ComboBox::from_id_salt("profil_actif")
            .selected_text(self.cfg.profils[actif].0.clone())
            .width(220.0)
            .show_ui(ui, |ui| {
                for (i, (nom, _)) in self.cfg.profils.iter().enumerate() {
                    ui.selectable_value(&mut self.cfg.actif, i, nom);
                }
            });
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if ui.add_enabled(!self.passe.is_empty(), egui::Button::new("Annuler")).clicked() {
                self.annuler();
            }
            if ui.add_enabled(!self.futur.is_empty(), egui::Button::new("Rétablir")).clicked() {
                self.retablir();
            }
        });
        if bouton(ui, "Afficher / masquer le viseur", CHAMP) {
            prevenir_overlay(M_BASCULER);
        }
    }
}

fn decaler(v: &mut Viseur, n: i32, dx: i32, dy: i32) {
    v.pixels = std::mem::take(&mut v.pixels)
        .into_iter()
        .map(|((x, y), c)| ((x + dx, y + dy), c))
        .filter(|((x, y), _)| (0..n).contains(x) && (0..n).contains(y))
        .collect();
    v.grille = n;
}

fn formes_vers_pixels(v: &mut Viseur, zone: Zone) {
    let mut w = v.clone();
    w.mode_pixels = false;
    w.contour = false;
    w.lisse = false;
    let img = dessiner(&w, zone, 0.0);
    let t = img.l.max(img.h);
    let n = if t > 81 { 80 + t % 2 } else { t };
    let (dx, dy) = ((n - img.l).div_euclid(2), (n - img.h).div_euclid(2));
    v.pixels.clear();
    for y in 0..img.h {
        for x in 0..img.l {
            let p = img.px[(y * img.l + x) as usize];
            let (a, b) = (x + dx, y + dy);
            if p[3] > 0 && (0..n).contains(&a) && (0..n).contains(&b) {
                v.pixels.insert((a, b), [p[0], p[1], p[2]]);
            }
        }
    }
    v.grille = n;
    v.mode_pixels = true;
}

/// Double la ligne et la colonne du milieu : le dessin reste symetrique.
fn corriger_parite(v: &mut Viseur) {
    let c = v.grille / 2;
    let places = |i: i32| if i < c { vec![i] } else if i == c { vec![i, i + 1] } else { vec![i + 1] };
    let mut p = BTreeMap::new();
    for ((x, y), coul) in &v.pixels {
        for a in places(*x) {
            for b in places(*y) {
                p.insert((a, b), *coul);
            }
        }
    }
    v.pixels = p;
    v.grille += 1;
}

fn appliquer_style(ctx: &egui::Context) {
    // Police de Windows, si elle est disponible.
    if let Ok(police) = std::fs::read("C:\\Windows\\Fonts\\segoeui.ttf") {
        let mut f = egui::FontDefinitions::default();
        f.font_data.insert("segoe".to_owned(), egui::FontData::from_owned(police).into());
        f.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "segoe".to_owned());
        ctx.set_fonts(f);
    }
    ctx.set_theme(egui::ThemePreference::Dark);
    let mut v = egui::Visuals::dark();
    v.panel_fill = FOND;
    v.window_fill = CARTE;
    v.extreme_bg_color = MENU;
    v.override_text_color = Some(TEXTE);
    v.selection.bg_fill = ACCENT;
    v.slider_trailing_fill = true;
    for w in [
        &mut v.widgets.noninteractive, &mut v.widgets.inactive, &mut v.widgets.hovered,
        &mut v.widgets.active, &mut v.widgets.open,
    ] {
        w.rounding = 6.0.into();
    }
    v.widgets.inactive.bg_fill = CHAMP;
    v.widgets.inactive.weak_bg_fill = CHAMP;
    v.widgets.hovered.bg_fill = ACCENT;
    v.widgets.active.bg_fill = ACCENT;
    ctx.all_styles_mut(move |s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = vec2(8.0, 7.0);
        s.spacing.button_padding = vec2(11.0, 5.0);
        s.spacing.slider_width = 130.0;
    });
}

impl eframe::App for Editeur {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Ctrl+Z / Ctrl+Y, sauf pendant la saisie d'un texte.
        if !ctx.wants_keyboard_input() {
            let (z, y) = ctx.input(|i| {
                let c = i.modifiers.ctrl;
                (c && i.key_pressed(egui::Key::Z), c && i.key_pressed(egui::Key::Y))
            });
            if z {
                self.annuler();
            } else if y {
                self.retablir();
            }
        }

        egui::SidePanel::left("menu")
            .resizable(false)
            .exact_width(170.0)
            .frame(egui::Frame::none().fill(MENU).inner_margin(12.0))
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.label(RichText::new("CrosshairFR").size(21.0).strong().color(Color32::WHITE));
                ui.label(RichText::new("version 4").size(12.0).color(DISCRET));
                ui.add_space(14.0);
                for (p, nom, _) in PAGES {
                    let choisi = self.page == p;
                    let texte = RichText::new(nom).size(14.5).color(if choisi { Color32::WHITE } else { DISCRET });
                    let b = egui::Button::new(texte)
                        .fill(if choisi { ACCENT } else { MENU })
                        .min_size(vec2(146.0, 34.0));
                    if ui.add(b).clicked() {
                        self.page = p;
                        self.confirmer = false;
                        if p == Page::Jeux {
                            self.programmes = programmes_ouverts();
                        }
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    let b = egui::Button::new(RichText::new("ARRÊTER").strong().color(Color32::WHITE))
                        .fill(ROUGE)
                        .min_size(vec2(146.0, 36.0));
                    if ui.add(b).on_hover_text("Ferme l'éditeur et le viseur").clicked() {
                        prevenir_overlay(M_STOP);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    ui.label(RichText::new("La croix ferme\nseulement l'éditeur.").size(11.5).color(DISCRET));
                });
            });

        egui::TopBottomPanel::bottom("message")
            .frame(egui::Frame::none().fill(MENU).inner_margin(8.0))
            .show(ctx, |ui| {
                let t = &self.cfg.touches;
                ui.label(RichText::new(&self.message).size(12.5));
                ui.label(
                    RichText::new(format!(
                        "{} : afficher/masquer    {} : éditeur    {} : profil suivant    {} : arrêter",
                        t[0], t[1], t[2], t[3]
                    ))
                    .size(11.5)
                    .color(DISCRET),
                );
            });

        egui::SidePanel::right("apercu")
            .resizable(false)
            .exact_width(258.0)
            .frame(egui::Frame::none().fill(MENU).inner_margin(14.0))
            .show(ctx, |ui| self.panneau_apercu(ui));

        egui::CentralPanel::default().frame(egui::Frame::none().fill(FOND).inner_margin(18.0)).show(ctx, |ui| {
            if let Some((_, nom, detail)) = PAGES.iter().find(|(p, _, _)| *p == self.page) {
                ui.label(RichText::new(*nom).size(23.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(*detail).color(DISCRET));
                ui.add_space(10.0);
            }
            egui::ScrollArea::vertical().id_salt(self.page as usize).auto_shrink([false, false]).show(ui, |ui| {
                match self.page {
                    Page::Profils => self.page_profils(ui),
                    Page::Jeux => self.page_jeux(ui),
                    Page::Options => self.page_options(ui),
                    page => {
                        let mut v = self.v().clone();
                        match page {
                            Page::Modeles => self.page_modeles(ui, &mut v),
                            Page::Reglages => self.page_reglages(ui, &mut v),
                            Page::Pixels => self.page_pixels(ui, &mut v),
                            Page::Effets => self.page_effets(ui, &mut v),
                            _ => self.page_position(ui, &mut v),
                        }
                        let i = self.cfg.actif;
                        self.cfg.profils[i].1 = v;
                    }
                }
            });
        });

        self.synchroniser(ctx);
    }
}

fn lancer_editeur() {
    let l = logo(64);
    let icone = egui::IconData { rgba: l.px.iter().flatten().copied().collect(), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120.0, 740.0])
            .with_min_inner_size([980.0, 600.0])
            .with_icon(icone),
        ..Default::default()
    };
    let _ = eframe::run_native(TITRE_EDITEUR, options, Box::new(|cc| Ok(Box::new(Editeur::new(cc)))));
}

// ===========================================================================
// Lancement
// ===========================================================================
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let a = |n: &str| args.iter().any(|x| x == n);
    if a("--editeur") {
        lancer_editeur();
    } else if a("--stop") {
        prevenir_overlay(M_STOP);
    } else if fenetre_overlay() != 0 {
        prevenir_overlay(M_OUVRIR);
    } else {
        lancer_overlay();
    }
}