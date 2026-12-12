// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright © 2026 Simone Nogara (Intarmour®)
//! Menu strings. English is the key; "{}" placeholders are filled in order.

use std::sync::OnceLock;

static LANG: OnceLock<usize> = OnceLock::new();

const LANGS: [&str; 6] = ["en", "it", "de", "fr", "es", "pt"];

// en, it, de, fr, es, pt
const TABLE: &[[&str; 6]] = &[
    ["Day", "Giorno", "Tag", "Jour", "Día", "Dia"],
    [
        "Transition",
        "Transizione",
        "Übergang",
        "Transition",
        "Transición",
        "Transição",
    ],
    ["Evening", "Sera", "Abend", "Soirée", "Tarde", "Noite"],
    [
        "Towards late night",
        "Verso la notte fonda",
        "Richtung späte Nacht",
        "Vers la nuit profonde",
        "Hacia la noche cerrada",
        "Rumo à madrugada",
    ],
    [
        "Late night",
        "Notte fonda",
        "Späte Nacht",
        "Nuit profonde",
        "Noche cerrada",
        "Madrugada",
    ],
    [
        "Off",
        "Disattivato",
        "Aus",
        "Désactivé",
        "Desactivado",
        "Desativado",
    ],
    [
        "Paused until {}",
        "In pausa fino alle {}",
        "Pausiert bis {}",
        "En pause jusqu'à {}",
        "En pausa hasta las {}",
        "Em pausa até {}",
    ],
    ["Active", "Attivo", "Aktiv", "Activé", "Activo", "Ativo"],
    ["Pause", "Pausa", "Pause", "Pause", "Pausa", "Pausa"],
    [
        "For 1 hour",
        "Per 1 ora",
        "Für 1 Stunde",
        "Pendant 1 heure",
        "Durante 1 hora",
        "Por 1 hora",
    ],
    [
        "Until sunrise",
        "Fino all'alba",
        "Bis Sonnenaufgang",
        "Jusqu'au lever du soleil",
        "Hasta el amanecer",
        "Até o nascer do sol",
    ],
    [
        "Resume",
        "Riprendi",
        "Fortsetzen",
        "Reprendre",
        "Reanudar",
        "Retomar",
    ],
    [
        "Warmer",
        "Più caldo",
        "Wärmer",
        "Plus chaud",
        "Más cálido",
        "Mais quente",
    ],
    [
        "Cooler",
        "Più freddo",
        "Kühler",
        "Plus froid",
        "Más frío",
        "Mais frio",
    ],
    [
        "Reset adjustment",
        "Annulla regolazione",
        "Anpassung zurücksetzen",
        "Annuler l'ajustement",
        "Restablecer ajuste",
        "Repor ajuste",
    ],
    ["Evening", "Sera", "Abend", "Soirée", "Tarde", "Noite"],
    [
        "Late night from {}",
        "Notte fonda dalle {}",
        "Späte Nacht ab {}",
        "Nuit profonde dès {}",
        "Noche cerrada desde las {}",
        "Madrugada a partir das {}",
    ],
    [
        "Late night off",
        "Notte fonda disattivata",
        "Späte Nacht aus",
        "Nuit profonde désactivée",
        "Noche cerrada desactivada",
        "Madrugada desativada",
    ],
    [
        "Schedule", "Orari", "Zeitplan", "Horaires", "Horario", "Horário",
    ],
    [
        "Sunrise and sunset ({})",
        "Alba e tramonto ({})",
        "Sonnenauf- und -untergang ({})",
        "Lever et coucher du soleil ({})",
        "Amanecer y atardecer ({})",
        "Nascer e pôr do sol ({})",
    ],
    [
        "Fixed times ({}–{})",
        "Orari fissi ({}–{})",
        "Feste Zeiten ({}–{})",
        "Horaires fixes ({}–{})",
        "Horario fijo ({}–{})",
        "Horário fixo ({}–{})",
    ],
    [
        "Today: sunrise {}, sunset {}",
        "Oggi: alba {}, tramonto {}",
        "Heute: Aufgang {}, Untergang {}",
        "Aujourd'hui : lever {}, coucher {}",
        "Hoy: amanecer {}, atardecer {}",
        "Hoje: nascer {}, pôr {}",
    ],
    [
        "Transition length",
        "Durata transizione",
        "Übergangsdauer",
        "Durée de transition",
        "Duración de la transición",
        "Duração da transição",
    ],
    ["{} min", "{} min", "{} Min.", "{} min", "{} min", "{} min"],
    [
        "Edit settings…",
        "Modifica impostazioni…",
        "Einstellungen bearbeiten…",
        "Modifier les réglages…",
        "Editar ajustes…",
        "Editar definições…",
    ],
    [
        "Start at login",
        "Avvia all'accesso",
        "Beim Anmelden starten",
        "Lancer à l'ouverture de session",
        "Iniciar al iniciar sesión",
        "Iniciar no login",
    ],
    [
        "About Tramonto™",
        "Informazioni su Tramonto™",
        "Über Tramonto™",
        "À propos de Tramonto™",
        "Acerca de Tramonto™",
        "Sobre o Tramonto™",
    ],
    [
        "Quit Tramonto™",
        "Esci da Tramonto™",
        "Tramonto™ beenden",
        "Quitter Tramonto™",
        "Salir de Tramonto™",
        "Sair do Tramonto™",
    ],
    [
        "Colour control: {}",
        "Controllo colore: {}",
        "Farbsteuerung: {}",
        "Contrôle des couleurs : {}",
        "Control de color: {}",
        "Controlo de cor: {}",
    ],
    [
        "Not working: {}",
        "Non funziona: {}",
        "Funktioniert nicht: {}",
        "Ne fonctionne pas : {}",
        "No funciona: {}",
        "Não funciona: {}",
    ],
    [
        "Sunrise",
        "Alba",
        "Sonnenaufgang",
        "Lever du soleil",
        "Amanecer",
        "Nascer do sol",
    ],
    [
        "Polar day or night: using fixed times",
        "Giorno o notte polare: uso gli orari fissi",
        "Polartag oder -nacht: feste Zeiten",
        "Jour ou nuit polaire : horaires fixes",
        "Día o noche polar: horario fijo",
        "Dia ou noite polar: horário fixo",
    ],
];

pub fn init(setting: &str) {
    let code = if setting != "auto" && !setting.is_empty() {
        setting.to_string()
    } else {
        ["LANGUAGE", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find(|v| !v.is_empty() && v != "C" && v != "POSIX")
            .unwrap_or_default()
    };
    let code = code
        .split([':', '_', '.', '-'])
        .next()
        .unwrap_or("")
        .to_lowercase();
    let idx = LANGS.iter().position(|l| *l == code).unwrap_or(0);
    let _ = LANG.set(idx);
}

pub fn tr(key: &str) -> String {
    let i = *LANG.get().unwrap_or(&0);
    TABLE
        .iter()
        .find(|row| row[0] == key)
        .map(|row| row[i].to_string())
        .unwrap_or_else(|| key.to_string())
}

pub fn trf(key: &str, args: &[&str]) -> String {
    let mut out = tr(key);
    for a in args {
        if let Some(p) = out.find("{}") {
            out.replace_range(p..p + 2, a);
        }
    }
    out
}
