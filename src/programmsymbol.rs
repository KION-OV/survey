//! Die Wortmarke im Arbeitsbereich ist unabhängig vom eigenen App-Symbol.
#[cfg(any(not(windows), test))]
const PNG: &[u8] = include_bytes!("../assets/KIONOV.survey.png");

pub fn fenster() -> Result<eframe::egui::IconData, String> {
    // Ein leeres IconData überlässt das Symbol dem Betriebssystem. Mit einem
    // PNG würde eframe erst im ersten Frame beide WM_SETICON-Werte durch
    // verkleinerte Kopien ersetzen. Ohne Angabe würde es sein eigenes Logo setzen.
    #[cfg(windows)]
    return Ok(eframe::egui::IconData::default());

    #[cfg(not(windows))]
    eframe::icon_data::from_png_bytes(PNG).map_err(|e| format!("SURVEY-Programmsymbol: {e}"))
}

#[cfg(windows)]
pub use windows::{elternkonsole, startfehler, Symbole};

#[cfg(windows)]
mod windows {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::ptr::null;
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::{
            Console::{
                AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_ERROR_HANDLE,
                STD_OUTPUT_HANDLE,
            },
            LibraryLoader::GetModuleHandleW,
        },
        UI::{
            HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi},
            WindowsAndMessaging::{
                DestroyIcon, LoadImageW, MessageBoxW, SendMessageW, HICON, ICON_BIG, ICON_SMALL,
                IMAGE_ICON, MB_ICONERROR, MB_OK, SM_CXICON, SM_CXSMICON, WM_SETICON,
            },
        },
    };

    // Der Explorer startet die GUI ohne zusätzliches Konsolenfenster mit fremdem
    // Symbol. Terminals und bereits umgeleitete Ausgaben der CLI bleiben nutzbar.
    fn ausgabe(kanal: u32) -> bool {
        // SAFETY: Nur den Wert des eigenen Standardhandles abfragen.
        let handle = unsafe { GetStdHandle(kanal) };
        !handle.is_null() && handle != INVALID_HANDLE_VALUE
    }

    pub fn elternkonsole() {
        if !ausgabe(STD_OUTPUT_HANDLE) && !ausgabe(STD_ERROR_HANDLE) {
            // SAFETY: Die Konsole des aufrufenden Prozesses anbinden, falls vorhanden.
            unsafe {
                AttachConsole(ATTACH_PARENT_PROCESS);
            }
        }
    }

    pub fn startfehler(text: &str) {
        if ausgabe(STD_ERROR_HANDLE)
            || std::env::args_os()
                .nth(1)
                .is_some_and(|p| p.to_string_lossy().starts_with('-'))
        {
            return;
        }
        let meldung: Vec<u16> = text.encode_utf16().chain([0]).collect();
        let titel: Vec<u16> = crate::profil::NAME.encode_utf16().chain([0]).collect();
        // SAFETY: Die beiden nullterminierten Texte bleiben bis zur Rückkehr gültig.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                meldung.as_ptr(),
                titel.as_ptr(),
                MB_OK | MB_ICONERROR,
            );
        }
    }

    // ID 1 verweist auf die eingebettete Symbolgruppe aus build.rs.
    fn laden(groesse: i32) -> std::io::Result<HICON> {
        // SAFETY: Das Prozessmodul bleibt geladen. Ohne LR_SHARED gehört das
        // Ergebnis uns und wird erst nach Ende der Fenstersitzung freigegeben.
        let icon = unsafe {
            LoadImageW(
                GetModuleHandleW(null()),
                1usize as _,
                IMAGE_ICON,
                groesse,
                groesse,
                0,
            )
        };
        if icon.is_null() {
            Err(std::io::Error::last_os_error())
        } else {
            Ok(icon)
        }
    }

    #[derive(Default)]
    pub struct Symbole(Vec<HICON>);

    impl Symbole {
        pub fn anbringen(&mut self, cc: &eframe::CreationContext<'_>) {
            let Ok(handle) = cc.window_handle() else {
                return;
            };
            let RawWindowHandle::Win32(fenster) = handle.as_raw() else {
                return;
            };
            let hwnd = fenster.hwnd.get() as _;
            // SAFETY: Das Fenster gehört dem laufenden Erzeugungsaufruf auf dem UI-Thread.
            let dpi = unsafe { GetDpiForWindow(hwnd) };
            // Windows kann aus ICON_BIG selbst ein kleines Symbol ableiten.
            // Darum die eigens gezeichnete kleine Größe zuletzt setzen.
            for (typ, mass) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
                // SAFETY: Systemmaße für die DPI des aktuellen Fensters.
                let px = unsafe { GetSystemMetricsForDpi(mass, dpi) };
                match laden(px) {
                    Ok(icon) => {
                        self.0.push(icon);
                        // SAFETY: HWND und HICON sind gültig. Das neue Symbol
                        // überlebt den Aufruf von run_native.
                        unsafe {
                            SendMessageW(hwnd, WM_SETICON, typ as usize, icon as isize);
                        }
                    }
                    Err(e) => {
                        eprintln!("Windows-Symbol ({px} px) konnte nicht geladen werden: {e}")
                    }
                }
            }
        }
    }

    impl Drop for Symbole {
        fn drop(&mut self) {
            for icon in self.0.drain(..) {
                // SAFETY: Ausschließlich eigene, nicht geteilte LoadImageW-Handles.
                unsafe {
                    DestroyIcon(icon);
                }
            }
        }
    }

    #[test]
    fn windows_liest_alle_eingebetteten_symbolgroessen() {
        use windows_sys::Win32::{
            System::LibraryLoader::{FindResourceW, LoadResource, LockResource, SizeofResource},
            UI::WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON},
        };
        fn res(id: u16, typ: *const u16) -> Vec<u8> {
            // SAFETY: Das eigene Modul bleibt geladen. Die Länge stammt von derselben Ressource.
            unsafe {
                let modul = GetModuleHandleW(null());
                let eintrag = FindResourceW(modul, id as usize as _, typ);
                assert!(!eintrag.is_null(), "Ressource {id} fehlt");
                let len = SizeofResource(modul, eintrag);
                let bytes = LockResource(LoadResource(modul, eintrag));
                assert!(!bytes.is_null() && len > 0);
                std::slice::from_raw_parts(bytes as *const u8, len as usize).to_vec()
            }
        }
        let ico = include_bytes!("../assets/KIONOV.survey.ico");
        let gruppe = res(1, RT_GROUP_ICON);
        let n = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        assert_eq!(&gruppe[..6], &ico[..6]);
        assert_eq!(gruppe.len(), 6 + 14 * n);
        let mut symbole = Symbole::default();
        let mut groessen = std::collections::BTreeSet::new();
        for (i, eintrag) in gruppe[6..].chunks_exact(14).enumerate() {
            let von = 6 + 16 * i;
            assert_eq!(&eintrag[..12], &ico[von..von + 12]);
            let id = u16::from_le_bytes([eintrag[12], eintrag[13]]);
            let start = u32::from_le_bytes(ico[von + 12..von + 16].try_into().unwrap()) as usize;
            let len = u32::from_le_bytes(eintrag[8..12].try_into().unwrap()) as usize;
            assert_eq!(res(id, RT_ICON), &ico[start..start + len]);
            let px = if eintrag[0] == 0 {
                256
            } else {
                eintrag[0] as i32
            };
            assert_eq!(eintrag[0], eintrag[1]);
            assert!(groessen.insert(px));
            symbole.0.push(laden(px).unwrap());
        }
        assert!([16, 24, 32, 48, 256].iter().all(|px| groessen.contains(px)));
    }
}

#[test]
fn gemeinsames_survey_symbol() {
    let bild = eframe::icon_data::from_png_bytes(PNG).unwrap();
    #[cfg(windows)]
    assert_eq!(fenster().unwrap(), eframe::egui::IconData::default());
    #[cfg(not(windows))]
    assert_eq!(fenster().unwrap(), bild);
    assert_eq!((bild.width, bild.height), (512, 512));
    assert!(bild.rgba.chunks_exact(4).any(|p| p[3] == 0));
    assert!(bild.rgba.chunks_exact(4).any(|p| p[3] == 255));
    assert_ne!(PNG, include_bytes!("../assets/KIONOV-128.png").as_slice());
}
