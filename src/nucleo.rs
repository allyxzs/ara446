//! Núcleo do ARA 446 — Moinho.
//!
//! Lê *logs* de build (texto) e monta o perfil: tempos por etapa,
//! gargalos, acertos de cache e regressões entre duas execuções.
//! O Moinho nunca executa build alheio: é leitura e conta, local.

use std::collections::HashMap;

/// Uma etapa do build com o tempo que ela levou.
#[derive(Debug, Clone, PartialEq)]
pub struct Etapa {
    pub nome: String,
    pub segundos: f64,
    /// `Some(true)` = veio do cache, `Some(false)` = cache miss,
    /// `None` = o log não disse.
    pub cache: Option<bool>,
}

/// O perfil extraído de um log.
#[derive(Debug, Clone, PartialEq)]
pub struct Perfil {
    pub etapas: Vec<Etapa>,
    /// Total declarado pelo próprio log (`total:`, `Finished in`, …).
    pub total_declarado: Option<f64>,
    pub cache_hits: u32,
    pub cache_misses: u32,
    pub linhas: usize,
    /// Etapas citadas sem tempo (ex.: `> Task :x` do Gradle sem profile).
    pub etapas_sem_tempo: Vec<String>,
    pub formatos: Vec<String>,
    pub avisos: Vec<String>,
}

impl Perfil {
    pub fn soma_etapas(&self) -> f64 {
        self.etapas.iter().map(|e| e.segundos).sum()
    }

    /// Total do build: o declarado, se houver; senão a soma das etapas.
    pub fn total(&self) -> f64 {
        self.total_declarado.unwrap_or_else(|| self.soma_etapas())
    }

    /// Tempo que o total declara mas nenhuma etapa explica (setup,
    /// fila, espera de lock…). Negativo vira zero aqui; o aviso conta.
    pub fn tempo_fora_das_etapas(&self) -> f64 {
        match self.total_declarado {
            Some(t) => (t - self.soma_etapas()).max(0.0),
            None => 0.0,
        }
    }

    pub fn taxa_cache(&self) -> Option<f64> {
        let n = self.cache_hits + self.cache_misses;
        if n == 0 {
            None
        } else {
            Some(self.cache_hits as f64 / n as f64)
        }
    }

    /// Etapas da mais lenta para a mais rápida (os gargalos primeiro).
    pub fn gargalos(&self) -> Vec<&Etapa> {
        let mut v: Vec<&Etapa> = self.etapas.iter().collect();
        v.sort_by(|a, b| b.segundos.partial_cmp(&a.segundos).unwrap());
        v
    }

    pub fn maior_etapa(&self) -> Option<&Etapa> {
        self.gargalos().into_iter().next()
    }

    /// Percentual de uma etapa sobre a soma das etapas.
    pub fn percentual(&self, e: &Etapa) -> f64 {
        let soma = self.soma_etapas();
        if soma <= 0.0 {
            0.0
        } else {
            e.segundos / soma * 100.0
        }
    }

    pub fn media(&self) -> f64 {
        if self.etapas.is_empty() {
            0.0
        } else {
            self.soma_etapas() / self.etapas.len() as f64
        }
    }

    pub fn mediana(&self) -> f64 {
        if self.etapas.is_empty() {
            return 0.0;
        }
        let mut v: Vec<f64> = self.etapas.iter().map(|e| e.segundos).collect();
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let meio = v.len() / 2;
        if v.len() % 2 == 1 {
            v[meio]
        } else {
            (v[meio - 1] + v[meio]) / 2.0
        }
    }

    /// Quantos builds caberiam numa hora, nesse ritmo.
    pub fn builds_por_hora(&self) -> f64 {
        let t = self.total();
        if t <= 0.0 {
            0.0
        } else {
            3600.0 / t
        }
    }

    /// Período de uma volta das pás do moinho, em escala 10×:
    /// um build de 104 s gira uma volta a cada 10,4 s.
    /// Limitado a [2, 20] s para a animação continuar legível.
    pub fn periodo_pas_segundos(&self) -> f64 {
        (self.total() / 10.0).clamp(2.0, 20.0)
    }

    /// Achados em linguagem de moleiro, derivados dos números.
    pub fn achados(&self) -> Vec<String> {
        let mut out = Vec::new();
        if let Some(m) = self.maior_etapa() {
            let pct = self.percentual(m);
            if pct >= 50.0 {
                out.push(format!(
                    "Comporta quase fechada: '{}' leva {}s ({:.1}% das etapas) — é o gargalo dominante.",
                    m.nome,
                    fmt_seg(m.segundos),
                    pct
                ));
            } else if pct >= 30.0 {
                out.push(format!(
                    "Maior saco: '{}' com {}s ({:.1}% das etapas).",
                    m.nome,
                    fmt_seg(m.segundos),
                    pct
                ));
            }
        }
        match self.taxa_cache() {
            Some(t) if t < 0.5 => out.push(format!(
                "Cache frio: só {:.1}% de acertos ({} hits, {} misses) — a água está passando sem moer.",
                t * 100.0,
                self.cache_hits,
                self.cache_misses
            )),
            Some(t) if t >= 0.8 => out.push(format!(
                "Cache quente: {:.1}% de acertos ({} hits, {} misses).",
                t * 100.0,
                self.cache_hits,
                self.cache_misses
            )),
            _ => {}
        }
        let fora = self.tempo_fora_das_etapas();
        let total = self.total();
        if total > 0.0 && fora / total > 0.2 {
            out.push(format!(
                "{}s ({:.1}% do total) fora das etapas — setup, fila ou espera que o log não nomeia.",
                fmt_seg(fora),
                fora / total * 100.0
            ));
        }
        for e in &self.etapas {
            if e.cache == Some(false) && e.segundos >= 10.0 {
                out.push(format!(
                    "'{}' refez o trabalho (cache miss) levando {}s.",
                    e.nome,
                    fmt_seg(e.segundos)
                ));
            }
        }
        if !self.etapas_sem_tempo.is_empty() {
            out.push(format!(
                "{} etapa(s) citadas sem tempo no log: {}.",
                self.etapas_sem_tempo.len(),
                self.etapas_sem_tempo.join(", ")
            ));
        }
        out
    }
}

/// Uma linha da comparação entre a execução anterior e a atual.
#[derive(Debug, Clone, PartialEq)]
pub struct DeltaEtapa {
    pub nome: String,
    pub antes: Option<f64>,
    pub agora: Option<f64>,
    pub delta_segundos: Option<f64>,
    pub delta_percentual: Option<f64>,
    /// "regressao" | "melhoria" | "nova" | "removida" | "estavel"
    pub tipo: &'static str,
}

/// Comparação entre dois perfis (anterior → atual).
#[derive(Debug, Clone, PartialEq)]
pub struct Comparacao {
    pub total_antes: f64,
    pub total_agora: f64,
    pub delta_segundos: f64,
    pub delta_percentual: f64,
    pub etapas: Vec<DeltaEtapa>,
}

impl Comparacao {
    pub fn regressoes(&self) -> Vec<&DeltaEtapa> {
        self.etapas.iter().filter(|e| e.tipo == "regressao").collect()
    }
    pub fn melhorias(&self) -> Vec<&DeltaEtapa> {
        self.etapas.iter().filter(|e| e.tipo == "melhoria").collect()
    }
    pub fn novas(&self) -> Vec<&DeltaEtapa> {
        self.etapas.iter().filter(|e| e.tipo == "nova").collect()
    }
    pub fn removidas(&self) -> Vec<&DeltaEtapa> {
        self.etapas.iter().filter(|e| e.tipo == "removida").collect()
    }
}

/// Regressão: piorou mais de 10% **e** mais de 1 s (ruído não conta).
/// Melhoria é o espelho.
pub fn comparar(antes: &Perfil, agora: &Perfil) -> Comparacao {
    let mut etapas = Vec::new();
    for e in &agora.etapas {
        match antes.etapas.iter().find(|a| a.nome == e.nome) {
            Some(a) => {
                let delta = e.segundos - a.segundos;
                let pct = if a.segundos > 0.0 {
                    Some(delta / a.segundos * 100.0)
                } else {
                    None
                };
                let tipo = match pct {
                    Some(p) if p > 10.0 && delta > 1.0 => "regressao",
                    Some(p) if p < -10.0 && delta < -1.0 => "melhoria",
                    _ => "estavel",
                };
                etapas.push(DeltaEtapa {
                    nome: e.nome.clone(),
                    antes: Some(a.segundos),
                    agora: Some(e.segundos),
                    delta_segundos: Some(delta),
                    delta_percentual: pct,
                    tipo,
                });
            }
            None => etapas.push(DeltaEtapa {
                nome: e.nome.clone(),
                antes: None,
                agora: Some(e.segundos),
                delta_segundos: None,
                delta_percentual: None,
                tipo: "nova",
            }),
        }
    }
    for a in &antes.etapas {
        if !agora.etapas.iter().any(|e| e.nome == a.nome) {
            etapas.push(DeltaEtapa {
                nome: a.nome.clone(),
                antes: Some(a.segundos),
                agora: None,
                delta_segundos: None,
                delta_percentual: None,
                tipo: "removida",
            });
        }
    }
    let (ta, tb) = (antes.total(), agora.total());
    Comparacao {
        total_antes: ta,
        total_agora: tb,
        delta_segundos: tb - ta,
        delta_percentual: if ta > 0.0 { (tb - ta) / ta * 100.0 } else { 0.0 },
        etapas,
    }
}

/// Formata segundos sem zeros à toa: 58 → "58", 4.5 → "4.5".
pub fn fmt_seg(v: f64) -> String {
    if (v - v.round()).abs() < 1e-9 {
        format!("{}", v.round() as i64)
    } else {
        let s = format!("{:.3}", v);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Converte uma duração textual em segundos.
/// Aceita `90s`, `500ms`, `2min`, `1m23s`, `1h 2m 3.4s`,
/// `1:23.4` (mm:ss) e `01:02:03` (hh:mm:ss).
pub fn parse_duracao(s: &str) -> Option<f64> {
    let s = s.trim().trim_end_matches(|c| c == '.' || c == ',' || c == ')');
    if s.is_empty() {
        return None;
    }
    // Relógio hh:mm:ss ou mm:ss
    if s.contains(':') && s.chars().all(|c| c.is_ascii_digit() || c == ':' || c == '.') {
        let partes: Vec<&str> = s.split(':').collect();
        if partes.len() == 2 || partes.len() == 3 {
            let mut total = 0.0;
            for p in &partes {
                total = total * 60.0 + p.parse::<f64>().ok()?;
            }
            return Some(total);
        }
        return None;
    }
    // Sequência de <número><unidade>
    let mut resto = s.replace(' ', "");
    let mut total = 0.0;
    let mut achou = false;
    while !resto.is_empty() {
        let corte = resto
            .find(|c: char| c.is_ascii_alphabetic())
            .unwrap_or(resto.len());
        if corte == 0 {
            return None;
        }
        let (num, depois) = resto.split_at(corte);
        let valor: f64 = num.replace(',', ".").parse().ok()?;
        let (mult, consumido) = if depois.starts_with("ms") {
            (0.001, 2)
        } else if depois.starts_with("min") {
            (60.0, 3)
        } else if depois.starts_with('h') {
            (3600.0, 1)
        } else if depois.starts_with('m') {
            (60.0, 1)
        } else if depois.starts_with('s') {
            (1.0, 1)
        } else {
            return None;
        };
        total += valor * mult;
        achou = true;
        resto = depois[consumido..].to_string();
    }
    if achou {
        Some(total)
    } else {
        None
    }
}

fn sem_ansi(linha: &str) -> String {
    let mut out = String::with_capacity(linha.len());
    let mut chars = linha.chars();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            // consome até a letra final da sequência CSI
            for c2 in chars.by_ref() {
                if c2.is_ascii_alphabetic() {
                    break;
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn registrar_formato(formatos: &mut Vec<String>, nome: &str) {
    if !formatos.iter().any(|f| f == nome) {
        formatos.push(nome.to_string());
    }
}

/// Soma na etapa de mesmo nome (ordem da primeira aparição preservada).
fn somar_etapa(etapas: &mut Vec<Etapa>, nome: &str, segundos: f64, cache: Option<bool>) {
    if let Some(e) = etapas.iter_mut().find(|e| e.nome == nome) {
        e.segundos += segundos;
        e.cache = match (e.cache, cache) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), _) | (_, Some(true)) => Some(true),
            _ => None,
        };
    } else {
        etapas.push(Etapa {
            nome: nome.to_string(),
            segundos,
            cache,
        });
    }
}

/// Extrai a duração do fim da linha: `nome: 12.3s`, `nome ... 1m 5s`,
/// `nome (12.3s)`. Devolve (segundos, prefixo limpo).
fn duracao_no_fim(linha: &str) -> Option<(f64, String)> {
    let limpa = linha.trim().trim_end_matches(')').trim();
    let tokens: Vec<&str> = limpa.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    // Tenta os últimos 3, 2 e 1 tokens como duração.
    for n in [3usize, 2, 1] {
        if tokens.len() <= n {
            continue;
        }
        let candidato = tokens[tokens.len() - n..].join(" ");
        let candidato = candidato.trim_start_matches('(');
        if let Some(seg) = parse_duracao(candidato) {
            let prefixo = tokens[..tokens.len() - n].join(" ");
            let prefixo = prefixo
                .trim_end_matches(|c| c == ':' || c == '.' || c == '-' || c == '(')
                .trim()
                .to_string();
            if !prefixo.is_empty() {
                return Some((seg, prefixo));
            }
        }
    }
    None
}

/// Número inteiro imediatamente antes de uma palavra (`12 hits`).
fn numero_antes(linha_lower: &str, palavra: &str) -> Option<u32> {
    let pos = linha_lower.find(palavra)?;
    let antes = linha_lower[..pos].trim_end();
    let digitos: String = antes
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit())
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digitos.parse().ok()
}

/// Número inteiro imediatamente depois de um marcador (`hits: 12`).
fn numero_depois(linha_lower: &str, marcador: &str) -> Option<u32> {
    let pos = linha_lower.find(marcador)? + marcador.len();
    let depois = linha_lower[pos..].trim_start_matches(|c| c == ':' || c == '=' || c == ' ');
    let digitos: String = depois.chars().take_while(|c| c.is_ascii_digit()).collect();
    digitos.parse().ok()
}

/// Marcador de relógio no início: `[00:01:23] nome`, `00:01:23 nome`,
/// `[123.4s] nome`. Devolve (instante em segundos, nome).
fn marcador_tempo(linha: &str) -> Option<(f64, String)> {
    let l = linha.trim();
    let (dentro, resto) = if let Some(sem) = l.strip_prefix('[') {
        let fim = sem.find(']')?;
        (&sem[..fim], sem[fim + 1..].trim())
    } else {
        let mut partes = l.splitn(2, char::is_whitespace);
        (partes.next()?, partes.next()?.trim())
    };
    if resto.is_empty() || resto.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    // Só é marcador se for relógio (com :) ou segundos decorridos.
    if dentro.contains(':') || dentro.ends_with('s') {
        let t = parse_duracao(dentro)?;
        return Some((t, resto.trim_end_matches(':').trim().to_string()));
    }
    None
}

/// Lê um log de build e monta o perfil. Erro se nada aproveitável.
pub fn parse_log(texto: &str) -> Result<Perfil, String> {
    let mut etapas: Vec<Etapa> = Vec::new();
    let mut total_declarado: Option<f64> = None;
    let mut cache_hits: u32 = 0;
    let mut cache_misses: u32 = 0;
    let mut etapas_sem_tempo: Vec<String> = Vec::new();
    let mut formatos: Vec<String> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();
    let mut marcadores: Vec<(f64, String)> = Vec::new();
    let mut docker_nomes: HashMap<String, String> = HashMap::new();
    let mut crates_compilando: u32 = 0;
    let mut linhas = 0usize;

    for bruta in texto.lines() {
        linhas += 1;
        let linha = sem_ansi(bruta);
        let l = linha.trim();
        if l.is_empty() || l.starts_with('#') && !l[1..].trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let lower = l.to_lowercase();

        // ---- Docker BuildKit: `#12 [build 3/5] RUN ...`, `#12 DONE 4.5s`, `#12 CACHED`
        if l.starts_with('#') {
            let mut partes = l.splitn(3, char::is_whitespace);
            let id = partes.next().unwrap_or("").to_string();
            let resto = l[id.len()..].trim();
            if let Some(seg_txt) = resto.strip_prefix("DONE ") {
                if let Some(seg) = parse_duracao(seg_txt.trim()) {
                    let nome = docker_nomes
                        .get(&id)
                        .cloned()
                        .unwrap_or_else(|| format!("passo {}", id));
                    somar_etapa(&mut etapas, &nome, seg, None);
                    registrar_formato(&mut formatos, "docker-buildkit");
                    continue;
                }
            }
            if resto == "CACHED" {
                let nome = docker_nomes
                    .get(&id)
                    .cloned()
                    .unwrap_or_else(|| format!("passo {}", id));
                somar_etapa(&mut etapas, &nome, 0.0, Some(true));
                cache_hits += 1;
                registrar_formato(&mut formatos, "docker-buildkit");
                continue;
            }
            if resto.starts_with("ERROR") {
                avisos.push(format!("Docker {}: {}", id, resto));
                continue;
            }
            if !resto.is_empty() && !resto.starts_with("DONE") {
                // Nome do passo: tira o `[build 3/5]` e limita o comando.
                let nome = match resto.find(']') {
                    Some(fim) => {
                        let cabeca = resto[1..fim].trim();
                        let comando = resto[fim + 1..].trim();
                        let comando: String = comando.chars().take(40).collect();
                        if comando.is_empty() {
                            cabeca.to_string()
                        } else {
                            format!("{} {}", cabeca, comando)
                        }
                    }
                    None => resto.chars().take(48).collect(),
                };
                docker_nomes.insert(id, nome);
                registrar_formato(&mut formatos, "docker-buildkit");
                continue;
            }
            continue;
        }

        // ---- Gradle: `> Task :compileJava`, `... FROM-CACHE`, `BUILD SUCCESSFUL in 42s`
        if let Some(resto) = l.strip_prefix("> Task ") {
            registrar_formato(&mut formatos, "gradle");
            let mut partes = resto.split_whitespace();
            let nome = partes.next().unwrap_or("").trim_start_matches(':').to_string();
            let estado = partes.next().unwrap_or("");
            match estado {
                "FROM-CACHE" | "UP-TO-DATE" => {
                    somar_etapa(&mut etapas, &nome, 0.0, Some(true));
                    cache_hits += 1;
                }
                _ => {
                    if !nome.is_empty() && !etapas_sem_tempo.contains(&nome) {
                        etapas_sem_tempo.push(nome);
                    }
                }
            }
            continue;
        }
        if lower.starts_with("build successful in ") || lower.starts_with("build failed in ") {
            if let Some((seg, _)) = duracao_no_fim(&format!("total {}", &l[lower.find(" in ").unwrap() + 4..])) {
                total_declarado = Some(seg);
            } else if let Some(seg) = parse_duracao(l[lower.find(" in ").unwrap() + 4..].trim()) {
                total_declarado = Some(seg);
            }
            registrar_formato(&mut formatos, "gradle");
            continue;
        }

        // ---- Cargo
        if l.starts_with("Compiling ") {
            crates_compilando += 1;
            registrar_formato(&mut formatos, "cargo");
            continue;
        }
        if l.starts_with("Fresh ") {
            cache_hits += 1;
            registrar_formato(&mut formatos, "cargo");
            continue;
        }
        if lower.starts_with("finished ") && lower.contains(" in ") {
            let pos = lower.rfind(" in ").unwrap() + 4;
            if let Some(seg) = parse_duracao(l[pos..].trim()) {
                total_declarado = Some(seg);
            }
            registrar_formato(&mut formatos, "cargo");
            continue;
        }
        if lower.contains("blocking waiting for file lock") {
            avisos.push("Cargo esperou o lock do diretório de build — builds concorrentes disputando a mesma pedra.".to_string());
            registrar_formato(&mut formatos, "cargo");
            continue;
        }

        // ---- Resumo de cache: `cache: 12 hits, 3 misses`, `cache hits: 12`
        if lower.contains("cache") && (lower.contains("hit") || lower.contains("miss")) {
            let hits = numero_antes(&lower, "hit").or_else(|| numero_depois(&lower, "hits"));
            let misses = numero_antes(&lower, "miss").or_else(|| numero_depois(&lower, "misses"));
            if hits.is_some() || misses.is_some() {
                cache_hits += hits.unwrap_or(0);
                cache_misses += misses.unwrap_or(0);
                registrar_formato(&mut formatos, "cache");
                continue;
            }
        }

        // ---- Total declarado
        let eh_total = lower.starts_with("total:")
            || lower.starts_with("total ")
            || lower.starts_with("tempo total")
            || lower.starts_with("elapsed")
            || lower.starts_with("real ")
            || lower.contains("built in ")
            || lower.contains("build finished in ")
            || lower.contains("done in ");
        if eh_total {
            if let Some((seg, _)) = duracao_no_fim(l) {
                total_declarado = Some(seg);
                registrar_formato(&mut formatos, "total-declarado");
                continue;
            }
        }

        // ---- Etapa explícita, com possível sufixo de cache
        let mut cache_etapa: Option<bool> = None;
        let mut corpo = l.to_string();
        for (sufixo, valor) in [
            ("(cache hit)", Some(true)),
            ("(cache miss)", Some(false)),
            ("[cache hit]", Some(true)),
            ("[cache miss]", Some(false)),
            ("— cache hit", Some(true)),
            ("— cache miss", Some(false)),
        ] {
            if lower.ends_with(sufixo) {
                cache_etapa = valor;
                corpo = l[..l.len() - sufixo.len()].trim().to_string();
                break;
            }
        }
        // Prefixos `[etapa]`, `etapa:`, `step:`
        let mut corpo_limpo = corpo.as_str();
        for prefixo in ["[etapa]", "[step]", "etapa:", "step:"] {
            if corpo_limpo.to_lowercase().starts_with(prefixo) {
                corpo_limpo = corpo_limpo[prefixo.len()..].trim();
                break;
            }
        }
        // `nome took 12s` / `nome demorou 12s` / `nome finished in 12s`
        let mut nome_e_seg: Option<(String, f64)> = None;
        for verbo in [" took ", " demorou ", " levou ", " finished in ", " completed in ", " terminou em "] {
            if let Some(pos) = corpo_limpo.to_lowercase().find(verbo) {
                let nome = corpo_limpo[..pos].trim().trim_end_matches(':').trim().to_string();
                if let Some(seg) = parse_duracao(corpo_limpo[pos + verbo.len()..].trim()) {
                    nome_e_seg = Some((nome, seg));
                }
                break;
            }
        }
        if nome_e_seg.is_none() {
            if let Some((seg, nome)) = duracao_no_fim(corpo_limpo) {
                // Nome plausível: curto, sem começar com dígito/símbolo de log.
                let palavras = nome.split_whitespace().count();
                let primeiro = nome.chars().next().unwrap_or(' ');
                if palavras <= 6
                    && nome.chars().count() <= 60
                    && (primeiro.is_alphabetic() || primeiro == '_' || primeiro == ':')
                    && !nome.contains("://")
                {
                    nome_e_seg = Some((nome.trim_start_matches(':').trim().to_string(), seg));
                }
            }
        }
        if let Some((nome, seg)) = nome_e_seg {
            if !nome.is_empty() {
                somar_etapa(&mut etapas, &nome, seg, cache_etapa);
                registrar_formato(&mut formatos, "etapas-explicitas");
                continue;
            }
        }

        // ---- Cache solto numa linha só
        if lower.contains("cache hit") || lower.ends_with("cached") {
            cache_hits += 1;
            registrar_formato(&mut formatos, "cache");
            continue;
        }
        if lower.contains("cache miss") {
            cache_misses += 1;
            registrar_formato(&mut formatos, "cache");
            continue;
        }

        // ---- Marcador de relógio (usado se não houver etapas explícitas)
        if let Some((t, nome)) = marcador_tempo(l) {
            marcadores.push((t, nome));
            registrar_formato(&mut formatos, "marcadores-tempo");
            continue;
        }
    }

    // Marcadores viram etapas pela diferença entre instantes vizinhos.
    if etapas.is_empty() && marcadores.len() >= 2 {
        for par in marcadores.windows(2) {
            let (t0, nome) = &par[0];
            let (t1, _) = &par[1];
            let seg = (t1 - t0).max(0.0);
            let fim = nome.to_lowercase();
            if fim == "fim" || fim == "end" || fim == "done" {
                continue;
            }
            somar_etapa(&mut etapas, nome, seg, None);
        }
        if total_declarado.is_none() {
            let primeiro = marcadores.first().unwrap().0;
            let ultimo = marcadores.last().unwrap().0;
            if ultimo > primeiro {
                total_declarado = Some(ultimo - primeiro);
            }
        }
    } else if !marcadores.is_empty() && !etapas.is_empty() {
        avisos.push("Havia marcadores de relógio e etapas com duração; valeram as durações explícitas.".to_string());
    }

    // Cargo sem etapas nomeadas: o total é a moagem das crates.
    if etapas.is_empty() && crates_compilando > 0 {
        if let Some(t) = total_declarado {
            somar_etapa(
                &mut etapas,
                &format!("compilar ({} crates)", crates_compilando),
                t,
                None,
            );
        }
    }
    // Só o total (ex.: Vite `built in 1.23s`): uma etapa só.
    if etapas.is_empty() {
        if let Some(t) = total_declarado {
            somar_etapa(&mut etapas, "build (total)", t, None);
        }
    }

    if etapas.is_empty() {
        return Err(
            "nenhuma etapa com tempo foi reconhecida neste log — veja os formatos aceitos no README"
                .to_string(),
        );
    }
    if let Some(t) = total_declarado {
        let soma: f64 = etapas.iter().map(|e| e.segundos).sum();
        if soma > t + 0.001 {
            avisos.push(format!(
                "As etapas somam {}s, mais que o total declarado de {}s — etapas em paralelo ou log de duas execuções misturadas.",
                fmt_seg(soma),
                fmt_seg(t)
            ));
        }
    }

    Ok(Perfil {
        etapas,
        total_declarado,
        cache_hits,
        cache_misses,
        linhas,
        etapas_sem_tempo,
        formatos,
        avisos,
    })
}
