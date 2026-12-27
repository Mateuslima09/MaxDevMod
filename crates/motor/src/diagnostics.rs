//! Automated diagnostic report generator for MaxDevMod support.
//!
//! Inspects ETS2 and ATS installations, `westplay.dll`, `westplay.scs`, `plugin.log`, `app.log`,
//! `game.log.txt`, and `game.crash.txt`, runs automated checks for the most common failure causes
//! (missing/outdated DLL, OpenGL instead of DirectX 11, game crashes, missing mod, unrecognized
//! screen), saves a single `.txt` report in `Documents\WestPlay\logs\`, and opens Explorer on it.

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticReportResult {
    pub path: String,
    pub summary: String,
    pub issues: Vec<String>,
}

/// Generates a full diagnostic report `.txt`, opens Explorer selecting it, and returns the
/// file path, concise summary, and list of detected issues.
pub fn generate(live_summary: &str) -> Result<DiagnosticReportResult, String> {
    generate_with(live_summary, &[])
}

/// [`generate`], with more sections (title, text) at the end: the Launcher adds its own log. The user's folder in
/// every path becomes `%USERPROFILE%`, so the report can be sent as it is.
pub fn generate_with(live_summary: &str, extras: &[(&str, String)]) -> Result<DiagnosticReportResult, String> {
    let mut out = String::with_capacity(32 * 1024);
    let mut issues: Vec<String> = Vec::new();

    let stamp = timestamp_compact();
    let _ = writeln!(out, "================================================================");
    let _ = writeln!(out, " MaxDevMod - Relatorio de Diagnostico / Support Report");
    let _ = writeln!(out, " Gerado em (UTC epoch): {stamp}");
    let _ = writeln!(out, " Versao do app: {}", env!("CARGO_PKG_VERSION"));
    let _ = writeln!(out, "================================================================\n");

    // Windows' own Documents: with OneDrive it isn't `%USERPROFILE%\Documents`, and the game's log was left out.
    let docs = westplay_setup::places::documents();
    let westplay_dir = docs.as_ref().map(|d| d.join(westplay_setup::names::DOCUMENTS_FOLDER));
    let logs_dir = westplay_dir
        .as_ref()
        .map(|d| d.join("logs"))
        .or_else(|| westplay_host::log::place().and_then(|p| p.parent().map(Path::to_path_buf)))
        .ok_or_else(|| "Nao foi possivel localizar a pasta de logs.".to_owned())?;
    let _ = fs::create_dir_all(&logs_dir);

    // 1. Check installed games & the plugin / the screens' mod
    let (dll_name, scs_name) = (westplay_setup::plugin::FILE_NAME, westplay_setup::game_mod::FILE_NAME);
    let games = westplay_setup::game::find();
    let mut games_section = String::new();
    if games.is_empty() {
        issues.push("Nenhum jogo (ETS2 ou ATS) foi encontrado automaticamente na Steam.".into());
        let _ = writeln!(games_section, "Nenhum jogo encontrado automaticamente.");
    }
    let bundled_dll = crate::LUGARES.get().and_then(|l| l.plugin.clone()).filter(|p| p.exists());
    let bundled_dll_len = bundled_dll.as_ref().and_then(|p| fs::metadata(p).ok().map(|m| m.len()));

    for game in &games {
        let name = if game.dir.to_string_lossy().to_lowercase().contains("euro") {
            "ETS2"
        } else {
            "ATS"
        };
        let _ = writeln!(games_section, "[{name}] Pasta: {}", game.dir.display());
        let _ = writeln!(games_section, "  Versao detectada: {:?}", game.version);

        let dll = game.plugins_dir().join(dll_name);
        if game.plugins_dir().join(westplay_setup::plugin::OLD_FILE_NAME).is_file() {
            issues.push(format!(
                "{name}: o plugin antigo {} ainda esta no jogo — instale o plugin pelo MaxDevMod com o jogo fechado.",
                westplay_setup::plugin::OLD_FILE_NAME
            ));
        }
        match fs::metadata(&dll) {
            Ok(meta) => {
                let _ = writeln!(games_section, "  {dll_name}: OK ({} bytes)", meta.len());
                if let Some(expected) = bundled_dll_len
                    && meta.len() != expected
                {
                    issues.push(format!(
                        "{name}: {dll_name} no jogo ({} bytes) diferente da versao do app ({expected} bytes) — reinstale o plugin pelo app com o jogo fechado.",
                        meta.len()
                    ));
                }
            }
            Err(_) => {
                let _ = writeln!(games_section, "  {dll_name}: AUSENTE ({})", dll.display());
                issues.push(format!("{name}: plugin {dll_name} nao esta instalado em bin/win_x64/plugins/."));
            }
        }

        if let Some(wp) = &westplay_dir {
            let sub = if name == "ETS2" { wp.join("ets2") } else { wp.clone() };
            let scs = sub.join(scs_name);
            match fs::metadata(&scs) {
                Ok(meta) => {
                    let _ = writeln!(games_section, "  {scs_name}: OK ({} bytes)", meta.len());
                }
                Err(_) => {
                    let _ = writeln!(games_section, "  {scs_name}: AUSENTE ({})", scs.display());
                    issues.push(format!("{name}: mod {scs_name} nao encontrado em {}.", sub.display()));
                }
            }
            let mod_screens = sub.join("mod_screens.txt");
            if let Ok(text) = fs::read_to_string(&mod_screens) {
                let count = text.lines().filter(|l| !l.trim().is_empty()).count();
                let _ = writeln!(games_section, "  mod_screens.txt: {count} tela(s) de mod mapeadas");
            }
        }
    }

    // 2. Inspect ETS2 & ATS game.log.txt and game.crash.txt
    let mut game_logs_section = String::new();
    if let Some(docs_dir) = &docs {
        for (label, folder) in [
            ("ETS2", "Euro Truck Simulator 2"),
            ("ATS", "American Truck Simulator"),
        ] {
            let gdir = docs_dir.join(folder);
            if !gdir.exists() {
                continue;
            }
            let crash = gdir.join("game.crash.txt");
            if let Ok(text) = fs::read_to_string(&crash) {
                let tail = last_lines(&text, 35);
                if !tail.trim().is_empty() {
                    let _ = writeln!(game_logs_section, "--- {label} game.crash.txt (ultimas 35 linhas) ---");
                    let _ = writeln!(game_logs_section, "{tail}\n");
                    let lower = tail.to_lowercase();
                    if let Some(dll) =
                        [dll_name, westplay_setup::plugin::OLD_FILE_NAME].into_iter().find(|d| lower.contains(d))
                    {
                        issues.push(format!(
                            "{label}: game.crash.txt menciona {dll} (possivel conflito ou versao incompativel do jogo)."
                        ));
                    } else {
                        issues.push(format!("{label}: existe um game.crash.txt registrado recentemente."));
                    }
                }
            }

            let glog = gdir.join("game.log.txt");
            if let Ok(text) = fs::read_to_string(&glog) {
                let lower = text.to_lowercase();
                if lower.contains("[gl]") && !lower.contains("[dx11]") {
                    issues.push(format!(
                        "{label}: o jogo foi aberto em OpenGL em vez de DirectX 11 — o MaxDevMod exige DirectX 11."
                    ));
                }
                if !lower.contains("loading 'maxdevmod'") && !lower.contains("loading 'westplay'") {
                    issues.push(format!(
                        "{label}: o game.log.txt nao mostra 'loading maxdevmod' — o jogo pode nao ter carregado a DLL."
                    ));
                }
                let interesting: Vec<&str> = text
                    .lines()
                    .filter(|l| {
                        let ll = l.to_lowercase();
                        ll.contains("maxdevmod")
                            || ll.contains("westplay")
                            || ll.contains("<error>")
                            || ll.contains("[dx11]")
                            || ll.contains("[gl]")
                            || ll.contains("euro truck simulator 2 init")
                            || ll.contains("american truck simulator init")
                            || ll.contains("failed to load")
                    })
                    .collect();
                let start = interesting.len().saturating_sub(60);
                let _ = writeln!(game_logs_section, "--- {label} game.log.txt (erros e linhas do MaxDevMod) ---");
                for line in &interesting[start..] {
                    let _ = writeln!(game_logs_section, "{line}");
                }
                let _ = writeln!(game_logs_section);
            }
        }
    }

    // 3. Inspect plugin.log and plugin.anterior.log
    let mut plugin_log_section = String::new();
    for fname in ["plugin.log", "plugin.anterior.log"] {
        let p = logs_dir.join(fname);
        if let Ok(text) = fs::read_to_string(&p)
            && !text.trim().is_empty()
        {
            if fname == "plugin.log" && text.contains("screen textures in use: 0") && !text.contains("live GPS fallback") {
                issues.push(
                    "plugin.log indica 'screen textures in use: 0' — nenhuma tela do MaxDevMod foi detectada no caminhao atual."
                        .into(),
                );
            }
            let _ = writeln!(plugin_log_section, "--- {fname} (ultimas 100 linhas) ---");
            let _ = writeln!(plugin_log_section, "{}\n", last_lines(&text, 100));
        }
    }

    // 4. Inspect app.log
    let mut app_log_section = String::new();
    if let Some(app_log) = westplay_host::log::place()
        && let Ok(text) = fs::read_to_string(app_log)
    {
        let _ = writeln!(app_log_section, "--- app.log ({}) (ultimas 100 linhas) ---", app_log.display());
        let _ = writeln!(app_log_section, "{}\n", last_lines(&text, 100));
    }

    // Assemble final report (summary first!)
    let _ = writeln!(out, "=== RESUMO AUTOMATICO DE VERIFICACAO ===");
    if issues.is_empty() {
        let _ = writeln!(out, "OK: Nenhum problema critico detectado automaticamente nos arquivos.");
    } else {
        for (i, issue) in issues.iter().enumerate() {
            let _ = writeln!(out, "{}. [ATENCAO] {issue}", i + 1);
        }
    }
    let _ = writeln!(out);

    let _ = writeln!(out, "=== ESTADO AO VIVO DO APP ===");
    let _ = writeln!(out, "{live_summary}\n");

    let _ = writeln!(out, "=== JOGOS E INSTALACAO ===");
    let _ = writeln!(out, "{games_section}");

    if !plugin_log_section.is_empty() {
        let _ = writeln!(out, "=== LOGS DO PLUGIN ===");
        let _ = writeln!(out, "{plugin_log_section}");
    }
    if !app_log_section.is_empty() {
        let _ = writeln!(out, "=== LOG DO APP ===");
        let _ = writeln!(out, "{app_log_section}");
    }
    if !game_logs_section.is_empty() {
        let _ = writeln!(out, "=== LOGS E CRASHES DO JOGO ===");
        let _ = writeln!(out, "{game_logs_section}");
    }

    for (title, text) in extras {
        let _ = writeln!(out, "=== {title} ===");
        let _ = writeln!(out, "{text}\n");
    }
    let out = without_user(&out);

    let report_path = logs_dir.join(format!("MaxDevMod-Diagnostico-{stamp}.txt"));
    fs::write(&report_path, &out).map_err(|e| format!("Falha ao salvar relatorio: {e}"))?;

    // Open Windows Explorer highlighting the newly created report file.
    let _ = Command::new("explorer.exe")
        .arg(format!("/select,{}", report_path.display()))
        .spawn();

    let summary = if issues.is_empty() {
        format!(
            "MaxDevMod {} — Relatorio salvo em {}\nNenhum problema critico detectado automaticamente.\n\n{}",
            env!("CARGO_PKG_VERSION"),
            report_path.display(),
            live_summary
        )
    } else {
        let bullet_list = issues
            .iter()
            .enumerate()
            .map(|(i, s)| format!("{}. {s}", i + 1))
            .collect::<Vec<_>>()
            .join("\n");
        format!(
            "MaxDevMod {} — Relatorio salvo em {}\nProblemas detectados:\n{}\n\n{}",
            env!("CARGO_PKG_VERSION"),
            report_path.display(),
            bullet_list,
            live_summary
        )
    };

    Ok(DiagnosticReportResult {
        path: report_path.display().to_string(),
        summary: without_user(&summary),
        issues,
    })
}

/// The multiplayer's part of the report (owner, 2026-12-23): the settings, and every line about it, which the logs' last
/// 100 lines may leave out. Never the room's code or password: a mark, to compare with the friend's.
/// `earlier`: the app's logs of the times before, the newest first.
pub fn multiplayer(
    settings: Option<&westplay_host::settings::MultiplayerSettings>,
    app_log: &str,
    earlier: &[String],
    game_log: &str,
) -> String {
    let mut out = String::new();
    match settings {
        Some(s) => {
            let _ = writeln!(out, "Multijogador: {}", if s.enabled { "ligado" } else { "DESLIGADO" });
            let _ = match s.room_mark().as_str() {
                "" => writeln!(out, "Sala: sem sala privada (automatico)"),
                mark => writeln!(out, "Sala: privada, marca {mark} (tem de ser igual a do amigo)"),
            };
        }
        None => out.push_str("Multijogador: ajustes nao encontrados\n"),
    }
    // Who spoke when only hides the rest.
    let ours = |l: &&str| l.contains("multijogador:") && !l.contains("você falou");
    let mut parts = vec![
        ("Conexao (app.log)".to_owned(), app_log.lines().filter(ours).collect::<Vec<_>>()),
        ("Convoy (game.log.txt)".to_owned(), game_log.lines().filter(|l| l.contains("[MP]")).collect()),
    ];
    for (n, log) in (1..).zip(earlier) {
        let lines: Vec<&str> = log.lines().filter(ours).collect();
        if !lines.is_empty() {
            // Its first line says the day.
            let day = log.lines().next().and_then(|l| l.split_once("started on ")).map_or("", |(_, day)| day);
            parts.push((format!("Conexao de antes (app.{n}.log) {day}"), lines));
        }
    }
    for (title, lines) in parts {
        let _ = writeln!(out, "\n--- {title} ---");
        if lines.is_empty() {
            out.push_str("(nada registrado)\n");
        }
        for line in &lines[lines.len().saturating_sub(200)..] {
            let _ = writeln!(out, "{line}");
        }
    }
    out
}

/// `text` with the user's folder (`C:\Users\<name>`, any case, either slash) written as `%USERPROFILE%`.
fn without_user(text: &str) -> String {
    match std::env::var("USERPROFILE") {
        Ok(profile) => without_folder(text, &profile),
        Err(_) => text.to_owned(),
    }
}

fn without_folder(text: &str, folder: &str) -> String {
    if folder.len() < 4 {
        return text.to_owned();
    }
    let mut out = text.to_owned();
    for form in [folder.to_owned(), folder.replace('\\', "/")] {
        let (lower_out, lower_form) = (out.to_ascii_lowercase(), form.to_ascii_lowercase());
        let mut result = String::with_capacity(out.len());
        let mut last = 0;
        for (i, _) in lower_out.match_indices(&lower_form) {
            // Only the whole folder name: `C:\Users\Maria` is not inside `C:\Users\Mariana`.
            let next = out[i + form.len()..].chars().next();
            if i < last || next.is_some_and(|c| c.is_alphanumeric() || "._-".contains(c)) {
                continue;
            }
            result.push_str(&out[last..i]);
            result.push_str("%USERPROFILE%");
            last = i + form.len();
        }
        result.push_str(&out[last..]);
        out = result;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{multiplayer, without_folder};
    use westplay_host::settings::MultiplayerSettings;

    #[test]
    fn the_multiplayers_part_never_has_the_rooms_code() {
        let app = "1  multijogador: hora da internet; o relógio do PC está 600 s atrasado\n2  outra coisa\n3  multijogador: você falou 2 s";
        let mine = MultiplayerSettings { enabled: true, room: "abcde-23456".into(), room_password: "segredo".into(), ..Default::default() };
        let text = multiplayer(Some(&mine), app, &["1  started on 2026-12-22\n2  multijogador: antes".into(), "1  nada".into()], "00 : [MP] Session running.\n00 : [ui] x");
        assert!(text.contains("ligado") && text.contains("600 s atrasado") && text.contains("Session running"), "{text}");
        assert!(text.contains("(app.1.log) 2026-12-22") && text.contains("multijogador: antes") && !text.contains("app.2"), "{text}");
        assert!(!text.contains("outra coisa") && !text.contains("falou") && !text.contains("[ui]"), "{text}");
        assert!(!text.to_uppercase().contains("ABCDE") && !text.contains("segredo"), "{text}");
        // The same room, typed another way, has the same mark; another password, another.
        let friend = MultiplayerSettings { room: "ABCDE23456".into(), ..mine.clone() };
        assert_eq!(mine.room_mark(), friend.room_mark());
        assert_ne!(mine.room_mark(), MultiplayerSettings { room_password: String::new(), ..mine }.room_mark());
        let off = multiplayer(Some(&MultiplayerSettings::default()), "", &[], "");
        assert!(off.contains("DESLIGADO") && off.contains("sem sala") && off.contains("nada registrado"), "{off}");
    }

    #[test]
    fn hides_the_user_folder() {
        let text = r"C:\Users\Maria\Documents\x.txt e c:\users\maria\AppData e C:/Users/Maria/y e C:\Users\Mariana";
        assert_eq!(
            without_folder(text, r"C:\Users\Maria"),
            r"%USERPROFILE%\Documents\x.txt e %USERPROFILE%\AppData e %USERPROFILE%/y e C:\Users\Mariana"
        );
    }
}

fn last_lines(text: &str, max: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(max);
    lines[start..].join("\n")
}

fn timestamp_compact() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
