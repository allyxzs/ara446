//! JSON mínimo, sem crates: escapar, extrair campos de texto e
//! serializar o perfil/comparação do Moinho.

use crate::nucleo::{Comparacao, Perfil};

pub fn escapar(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn numero(v: f64) -> String {
    if !v.is_finite() {
        return "null".to_string();
    }
    let s = format!("{:.4}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" {
        "0".to_string()
    } else {
        s.to_string()
    }
}

fn numero_opt(v: Option<f64>) -> String {
    match v {
        Some(x) => numero(x),
        None => "null".to_string(),
    }
}

fn lista_textos(itens: &[String]) -> String {
    let partes: Vec<String> = itens.iter().map(|i| format!("\"{}\"", escapar(i))).collect();
    format!("[{}]", partes.join(","))
}

/// Extrai um campo de texto de um objeto JSON simples.
/// Devolve `None` se o campo não existir ou não for texto válido.
pub fn campo_texto(json: &str, campo: &str) -> Option<String> {
    let chave = format!("\"{}\"", campo);
    let mut busca = 0usize;
    loop {
        let pos = json[busca..].find(&chave)? + busca;
        let depois = json[pos + chave.len()..].trim_start();
        if let Some(resto) = depois.strip_prefix(':') {
            let resto = resto.trim_start();
            if let Some(texto) = resto.strip_prefix('"') {
                return ler_texto_json(texto);
            }
            return None;
        }
        busca = pos + chave.len();
    }
}

fn ler_texto_json(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    loop {
        match chars.next()? {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'b' => out.push('\u{0008}'),
                'f' => out.push('\u{000c}'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    if hex.len() != 4 {
                        return None;
                    }
                    let mut codigo = u32::from_str_radix(&hex, 16).ok()?;
                    // Par substituto (surrogate) para fora do BMP.
                    if (0xD800..0xDC00).contains(&codigo) {
                        let resto: String = chars.by_ref().take(6).collect();
                        if resto.starts_with("\\u") {
                            let baixo = u32::from_str_radix(&resto[2..], 16).ok()?;
                            codigo = 0x10000 + ((codigo - 0xD800) << 10) + (baixo - 0xDC00);
                        } else {
                            return None;
                        }
                    }
                    out.push(char::from_u32(codigo)?);
                }
                _ => return None,
            },
            c => out.push(c),
        }
    }
}

pub fn perfil_json(perfil: &Perfil, comparacao: Option<&Comparacao>) -> String {
    let etapas: Vec<String> = perfil
        .etapas
        .iter()
        .map(|e| {
            let cache = match e.cache {
                Some(true) => "\"hit\"",
                Some(false) => "\"miss\"",
                None => "null",
            };
            format!(
                "{{\"nome\":\"{}\",\"segundos\":{},\"percentual\":{},\"cache\":{}}}",
                escapar(&e.nome),
                numero(e.segundos),
                numero(perfil.percentual(e)),
                cache
            )
        })
        .collect();
    let gargalos: Vec<String> = perfil
        .gargalos()
        .iter()
        .map(|e| format!("\"{}\"", escapar(&e.nome)))
        .collect();
    let maior = match perfil.maior_etapa() {
        Some(e) => format!("\"{}\"", escapar(&e.nome)),
        None => "null".to_string(),
    };
    let taxa = match perfil.taxa_cache() {
        Some(t) => numero(t * 100.0),
        None => "null".to_string(),
    };
    let comp = match comparacao {
        Some(c) => {
            let itens: Vec<String> = c
                .etapas
                .iter()
                .map(|d| {
                    format!(
                        "{{\"nome\":\"{}\",\"antes\":{},\"agora\":{},\"delta_segundos\":{},\"delta_percentual\":{},\"tipo\":\"{}\"}}",
                        escapar(&d.nome),
                        numero_opt(d.antes),
                        numero_opt(d.agora),
                        numero_opt(d.delta_segundos),
                        numero_opt(d.delta_percentual),
                        d.tipo
                    )
                })
                .collect();
            format!(
                "{{\"total_antes\":{},\"total_agora\":{},\"delta_segundos\":{},\"delta_percentual\":{},\"regressoes\":{},\"melhorias\":{},\"novas\":{},\"removidas\":{},\"etapas\":[{}]}}",
                numero(c.total_antes),
                numero(c.total_agora),
                numero(c.delta_segundos),
                numero(c.delta_percentual),
                c.regressoes().len(),
                c.melhorias().len(),
                c.novas().len(),
                c.removidas().len(),
                itens.join(",")
            )
        }
        None => "null".to_string(),
    };
    format!(
        "{{\"etapas\":[{}],\"soma_etapas\":{},\"total_declarado\":{},\"total\":{},\
         \"tempo_fora_das_etapas\":{},\"cache\":{{\"hits\":{},\"misses\":{},\"taxa_percentual\":{}}},\
         \"gargalos\":[{}],\"maior_etapa\":{},\"media_segundos\":{},\"mediana_segundos\":{},\
         \"builds_por_hora\":{},\"periodo_pas_segundos\":{},\"linhas\":{},\
         \"etapas_sem_tempo\":{},\"formatos\":{},\"avisos\":{},\"achados\":{},\"comparacao\":{}}}",
        etapas.join(","),
        numero(perfil.soma_etapas()),
        numero_opt(perfil.total_declarado),
        numero(perfil.total()),
        numero(perfil.tempo_fora_das_etapas()),
        perfil.cache_hits,
        perfil.cache_misses,
        taxa,
        gargalos.join(","),
        maior,
        numero(perfil.media()),
        numero(perfil.mediana()),
        numero(perfil.builds_por_hora()),
        numero(perfil.periodo_pas_segundos()),
        perfil.linhas,
        lista_textos(&perfil.etapas_sem_tempo),
        lista_textos(&perfil.formatos),
        lista_textos(&perfil.avisos),
        lista_textos(&perfil.achados()),
        comp
    )
}

pub fn erro_json(mensagem: &str) -> String {
    format!("{{\"erro\":\"{}\"}}", escapar(mensagem))
}
