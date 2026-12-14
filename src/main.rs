//! CLI do ARA 446 — Moinho.
//!
//! `demo` · `scan <log> [log-anterior]` · `serve [porta]` ·
//! `grafico [caminho]` · `help`. Só lê logs; nunca executa build.

use std::process::ExitCode;

use ara446::exemplo::{LOG_ANTERIOR, LOG_ATUAL};
use ara446::grafico::grafico_svg;
use ara446::nucleo::{comparar, fmt_seg, parse_log, Comparacao, Perfil};
use ara446::web::{servir, PORTA_PADRAO};

fn sinal(v: f64) -> String {
    if v > 0.0 { format!("+{}", fmt_seg(v)) } else { fmt_seg(v) }
}

fn imprimir(perfil: &Perfil, comparacao: Option<&Comparacao>) {
    println!(
        "Moinho — perfil do build ({} linhas lidas{})",
        perfil.linhas,
        if perfil.formatos.is_empty() {
            String::new()
        } else {
            format!("; formatos: {}", perfil.formatos.join(", "))
        }
    );
    println!();
    println!("Sacos de farinha (etapas, na ordem do log):");
    for e in &perfil.etapas {
        let cache = match e.cache {
            Some(true) => "  [cache hit]",
            Some(false) => "  [cache miss]",
            None => "",
        };
        println!(
            "  {:<28} {:>8}s  {:>5.1}%{}",
            e.nome,
            fmt_seg(e.segundos),
            perfil.percentual(e),
            cache
        );
    }
    println!();
    println!("Comportas (gargalos, do maior para o menor):");
    for e in perfil.gargalos() {
        println!("  {:<28} {:>8}s  {:>5.1}%", e.nome, fmt_seg(e.segundos), perfil.percentual(e));
    }
    println!();
    println!("Soma das etapas:        {}s", fmt_seg(perfil.soma_etapas()));
    match perfil.total_declarado {
        Some(t) => println!("Total declarado:        {}s", fmt_seg(t)),
        None => println!("Total declarado:        (o log não declarou)"),
    }
    println!("Tempo fora das etapas:  {}s", fmt_seg(perfil.tempo_fora_das_etapas()));
    match perfil.taxa_cache() {
        Some(t) => println!(
            "Cache:                  {} hits, {} misses ({:.1}% de acertos)",
            perfil.cache_hits,
            perfil.cache_misses,
            t * 100.0
        ),
        None => println!("Cache:                  sem dados no log"),
    }
    println!("Média por etapa:        {}s", fmt_seg(perfil.media()));
    println!("Mediana por etapa:      {}s", fmt_seg(perfil.mediana()));
    println!("Ritmo:                  {:.3} builds/hora", perfil.builds_por_hora());
    println!(
        "Pás do moinho:          uma volta a cada {}s (escala 10×)",
        fmt_seg(perfil.periodo_pas_segundos())
    );
    let achados = perfil.achados();
    if !achados.is_empty() || !perfil.avisos.is_empty() {
        println!();
        println!("Anotações do moleiro:");
        for a in achados.iter().chain(perfil.avisos.iter()) {
            println!("  - {}", a);
        }
    }
    if let Some(c) = comparacao {
        println!();
        println!(
            "Contra a execução anterior: {}s → {}s ({}s, {:+.3}%)",
            fmt_seg(c.total_antes),
            fmt_seg(c.total_agora),
            sinal(c.delta_segundos),
            c.delta_percentual
        );
        for d in &c.etapas {
            match d.tipo {
                "regressao" => println!(
                    "  REGRESSÃO  {:<24} {}s → {}s ({}s, {:+.3}%)",
                    d.nome,
                    fmt_seg(d.antes.unwrap()),
                    fmt_seg(d.agora.unwrap()),
                    sinal(d.delta_segundos.unwrap()),
                    d.delta_percentual.unwrap()
                ),
                "melhoria" => println!(
                    "  melhoria   {:<24} {}s → {}s ({}s, {:+.3}%)",
                    d.nome,
                    fmt_seg(d.antes.unwrap()),
                    fmt_seg(d.agora.unwrap()),
                    sinal(d.delta_segundos.unwrap()),
                    d.delta_percentual.unwrap()
                ),
                "nova" => println!("  nova       {:<24} {}s", d.nome, fmt_seg(d.agora.unwrap())),
                "removida" => {
                    println!("  removida   {:<24} era {}s", d.nome, fmt_seg(d.antes.unwrap()))
                }
                _ => println!(
                    "  estável    {:<24} {}s → {}s",
                    d.nome,
                    fmt_seg(d.antes.unwrap()),
                    fmt_seg(d.agora.unwrap())
                ),
            }
        }
        println!(
            "Resumo: {} regressão(ões), {} melhoria(s), {} nova(s), {} removida(s).",
            c.regressoes().len(),
            c.melhorias().len(),
            c.novas().len(),
            c.removidas().len()
        );
    }
}

fn ajuda() {
    println!("ARA 446 — Moinho · o build, moído etapa por etapa");
    println!();
    println!("Perfil de build local a partir de logs: tempos por etapa,");
    println!("gargalos, cache hits e regressões entre execuções.");
    println!("Só lê logs — nunca executa build alheio. 100% local.");
    println!();
    println!("Uso:");
    println!("  bin/ara446 demo                      demonstração determinística");
    println!("  bin/ara446 scan <log> [anterior]     perfila um log (e compara)");
    println!("  bin/ara446 serve [porta]             moinho em http://127.0.0.1:4460");
    println!("  bin/ara446 grafico [caminho]         regenera o grafico.svg");
    println!("  bin/ara446 help                      esta ajuda");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let comando = args.first().map(|s| s.as_str()).unwrap_or("help");
    match comando {
        "demo" => {
            let atual = parse_log(LOG_ATUAL).expect("exemplo atual válido");
            let anterior = parse_log(LOG_ANTERIOR).expect("exemplo anterior válido");
            let comp = comparar(&anterior, &atual);
            imprimir(&atual, Some(&comp));
            ExitCode::SUCCESS
        }
        "scan" => {
            let Some(caminho) = args.get(1) else {
                eprintln!("uso: bin/ara446 scan <log> [log-anterior]");
                return ExitCode::from(2);
            };
            let texto = match std::fs::read_to_string(caminho) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("não consegui ler {}: {}", caminho, e);
                    return ExitCode::from(2);
                }
            };
            let atual = match parse_log(&texto) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{}: {}", caminho, e);
                    return ExitCode::from(2);
                }
            };
            let comp = match args.get(2) {
                Some(antes_caminho) => {
                    let antes_txt = match std::fs::read_to_string(antes_caminho) {
                        Ok(t) => t,
                        Err(e) => {
                            eprintln!("não consegui ler {}: {}", antes_caminho, e);
                            return ExitCode::from(2);
                        }
                    };
                    match parse_log(&antes_txt) {
                        Ok(antes) => Some(comparar(&antes, &atual)),
                        Err(e) => {
                            eprintln!("{}: {}", antes_caminho, e);
                            return ExitCode::from(2);
                        }
                    }
                }
                None => None,
            };
            imprimir(&atual, comp.as_ref());
            ExitCode::SUCCESS
        }
        "serve" => {
            let porta = match args.get(1) {
                Some(p) => match p.parse::<u16>() {
                    Ok(n) => n,
                    Err(_) => {
                        eprintln!("porta inválida: {}", p);
                        return ExitCode::from(2);
                    }
                },
                None => PORTA_PADRAO,
            };
            match servir(porta) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("não consegui escutar em 127.0.0.1:{}: {}", porta, e);
                    ExitCode::from(2)
                }
            }
        }
        "grafico" => {
            let destino = args
                .get(1)
                .cloned()
                .unwrap_or_else(|| "assets/grafico.svg".to_string());
            match std::fs::write(&destino, grafico_svg()) {
                Ok(()) => {
                    println!("gráfico gravado em {}", destino);
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("não consegui gravar {}: {}", destino, e);
                    ExitCode::from(2)
                }
            }
        }
        "help" | "--help" | "-h" => {
            ajuda();
            ExitCode::SUCCESS
        }
        outro => {
            eprintln!("comando desconhecido: {}", outro);
            ajuda();
            ExitCode::from(2)
        }
    }
}
