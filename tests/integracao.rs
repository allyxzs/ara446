use ara446::exemplo::{LOG_ANTERIOR, LOG_ATUAL};
use ara446::grafico::grafico_svg;
use ara446::json::campo_texto;
use ara446::nucleo::{comparar, parse_duracao, parse_log};
use ara446::web::tratar;

fn perto(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.001
}

#[test]
fn duracoes_em_varios_formatos() {
    assert!(perto(parse_duracao("90s").unwrap(), 90.0));
    assert!(perto(parse_duracao("500ms").unwrap(), 0.5));
    assert!(perto(parse_duracao("2min").unwrap(), 120.0));
    assert!(perto(parse_duracao("1m23s").unwrap(), 83.0));
    assert!(perto(parse_duracao("1h 2m 3.4s").unwrap(), 3723.4));
    assert!(perto(parse_duracao("1:23.4").unwrap(), 83.4));
    assert!(perto(parse_duracao("01:02:03").unwrap(), 3723.0));
    assert!(parse_duracao("banana").is_none());
    assert!(parse_duracao("").is_none());
}

#[test]
fn exemplo_valores_ancora() {
    let atual = parse_log(LOG_ATUAL).unwrap();
    assert_eq!(atual.etapas.len(), 5);
    assert!(perto(atual.soma_etapas(), 100.0));
    assert!(perto(atual.total(), 104.0));
    assert!(perto(atual.tempo_fora_das_etapas(), 4.0));
    let maior = atual.maior_etapa().unwrap();
    assert_eq!(maior.nome, "compilar");
    assert!(perto(maior.segundos, 58.0));
    assert!(perto(atual.percentual(maior), 58.0));
    assert_eq!(atual.cache_hits, 12);
    assert_eq!(atual.cache_misses, 3);
    assert!(perto(atual.taxa_cache().unwrap(), 0.8));
    assert!(perto(atual.media(), 20.0));
    assert!(perto(atual.mediana(), 8.0));
    assert!(perto(atual.builds_por_hora(), 34.615));
    assert!(perto(atual.periodo_pas_segundos(), 10.4));
    assert_eq!(atual.gargalos()[0].nome, "compilar");
    assert_eq!(atual.gargalos()[1].nome, "testar");
}

#[test]
fn exemplo_comparacao_regressao_e_melhoria() {
    let atual = parse_log(LOG_ATUAL).unwrap();
    let anterior = parse_log(LOG_ANTERIOR).unwrap();
    assert!(perto(anterior.soma_etapas(), 93.0));
    assert!(perto(anterior.total(), 96.0));
    assert!(perto(anterior.taxa_cache().unwrap(), 5.0 / 15.0));
    let c = comparar(&anterior, &atual);
    assert!(perto(c.delta_segundos, 8.0));
    assert!(perto(c.delta_percentual, 8.333));
    assert_eq!(c.regressoes().len(), 1);
    assert_eq!(c.regressoes()[0].nome, "compilar");
    assert!(perto(c.regressoes()[0].delta_segundos.unwrap(), 16.0));
    assert!(perto(c.regressoes()[0].delta_percentual.unwrap(), 38.095));
    assert_eq!(c.melhorias().len(), 1);
    assert_eq!(c.melhorias()[0].nome, "dependencias");
    assert!(perto(c.melhorias()[0].delta_percentual.unwrap(), -77.778));
    assert_eq!(c.novas().len(), 1);
    assert_eq!(c.novas()[0].nome, "lint");
    assert_eq!(c.removidas().len(), 0);
    let testar = c.etapas.iter().find(|e| e.nome == "testar").unwrap();
    assert_eq!(testar.tipo, "estavel");
}

#[test]
fn regressao_exige_percentual_e_segundos() {
    // +50% mas só +0,5s: ruído, não regressão.
    let antes = parse_log("mini: 1.0s\ntotal: 1.0s\n").unwrap();
    let agora = parse_log("mini: 1.5s\ntotal: 1.5s\n").unwrap();
    let c = comparar(&antes, &agora);
    assert_eq!(c.regressoes().len(), 0);
    assert_eq!(c.etapas[0].tipo, "estavel");
}

#[test]
fn docker_buildkit_done_e_cached() {
    let log = "\
#8 [build 1/3] FROM docker.io/library/rust:1.80
#8 DONE 2.5s
#9 [build 2/3] RUN cargo fetch
#9 CACHED
#10 [build 3/3] RUN cargo build --release
#10 DONE 47.5s
";
    let p = parse_log(log).unwrap();
    assert_eq!(p.etapas.len(), 3);
    assert!(perto(p.soma_etapas(), 50.0));
    assert_eq!(p.cache_hits, 1);
    assert!(p.formatos.contains(&"docker-buildkit".to_string()));
    let fetch = p.etapas.iter().find(|e| e.nome.contains("cargo fetch")).unwrap();
    assert_eq!(fetch.cache, Some(true));
    assert!(perto(fetch.segundos, 0.0));
}

#[test]
fn gradle_from_cache_e_total() {
    let log = "\
> Task :compileJava FROM-CACHE
> Task :test UP-TO-DATE
> Task :jar
BUILD SUCCESSFUL in 42s
";
    let p = parse_log(log).unwrap();
    assert!(perto(p.total(), 42.0));
    assert_eq!(p.cache_hits, 2);
    assert_eq!(p.etapas_sem_tempo, vec!["jar".to_string()]);
}

#[test]
fn cargo_compiling_fresh_finished() {
    let log = "\
   Compiling foo v0.1.0
   Compiling bar v0.2.0
       Fresh baz v0.3.0
    Finished `release` profile [optimized] target(s) in 12.34s
";
    let p = parse_log(log).unwrap();
    assert!(perto(p.total(), 12.34));
    assert_eq!(p.cache_hits, 1);
    assert_eq!(p.etapas.len(), 1);
    assert_eq!(p.etapas[0].nome, "compilar (2 crates)");
}

#[test]
fn marcadores_de_relogio_viram_etapas() {
    let log = "\
[00:00:00] dependencias
[00:00:18] compilar
[00:01:00] testar
[00:01:25] fim
";
    let p = parse_log(log).unwrap();
    assert_eq!(p.etapas.len(), 3);
    assert!(perto(p.etapas[0].segundos, 18.0));
    assert!(perto(p.etapas[1].segundos, 42.0));
    assert!(perto(p.etapas[2].segundos, 25.0));
    assert!(perto(p.total(), 85.0));
}

#[test]
fn verbos_e_formatos_explicitos() {
    let log = "\
dependencias took 18s
compilar demorou 1m 2s
testar ... 25.0s
empacotar (8.5s)
cache hits: 7
cache misses: 3
✓ built in 113.5s
";
    let p = parse_log(log).unwrap();
    assert_eq!(p.etapas.len(), 4);
    assert!(perto(p.soma_etapas(), 113.5));
    assert!(perto(p.total(), 113.5));
    assert_eq!(p.cache_hits, 7);
    assert_eq!(p.cache_misses, 3);
}

#[test]
fn etapas_repetidas_somam() {
    let p = parse_log("compilar: 10s\ncompilar: 5s\ntestar: 3s\n").unwrap();
    assert_eq!(p.etapas.len(), 2);
    assert!(perto(p.etapas[0].segundos, 15.0));
}

#[test]
fn log_sem_etapas_e_erro() {
    assert!(parse_log("olá mundo\nsem tempos aqui\n").is_err());
    assert!(parse_log("").is_err());
}

#[test]
fn soma_maior_que_total_avisa_paralelismo() {
    let p = parse_log("a: 60s\nb: 60s\ntotal: 90s\n").unwrap();
    assert!(p.avisos.iter().any(|a| a.contains("paralelo")));
}

#[test]
fn json_campo_texto_com_escapes() {
    let corpo = "{\"texto\":\"compilar: 5s\\ntotal: 6s\",\"anterior\":\"\"}";
    assert_eq!(campo_texto(corpo, "texto").unwrap(), "compilar: 5s\ntotal: 6s");
    assert_eq!(campo_texto(corpo, "anterior").unwrap(), "");
    assert!(campo_texto(corpo, "nada").is_none());
    assert!(campo_texto("{\"texto\":42}", "texto").is_none());
}

#[test]
fn api_status_200_400_404_405() {
    let (status, _, corpo) = tratar("GET", "/api/exemplo", "");
    assert_eq!(status, 200);
    assert!(corpo.contains("\"maior_etapa\":\"compilar\""));
    assert!(corpo.contains("\"total\":104"));
    assert!(corpo.contains("\"regressoes\":1"));

    let (status, _, _) = tratar("GET", "/", "");
    assert_eq!(status, 200);

    let (status, _, corpo) = tratar(
        "POST",
        "/api/analisar",
        "{\"texto\":\"compilar: 5s\\ntotal: 6s\"}",
    );
    assert_eq!(status, 200);
    assert!(corpo.contains("\"comparacao\":null"));

    let (status, _, _) = tratar("POST", "/api/analisar", "{}");
    assert_eq!(status, 400);
    let (status, _, _) = tratar("POST", "/api/analisar", "{\"texto\":\"sem tempos\"}");
    assert_eq!(status, 400);
    let (status, _, _) = tratar(
        "POST",
        "/api/analisar",
        "{\"texto\":\"a: 5s\",\"anterior\":\"lixo\"}",
    );
    assert_eq!(status, 400);

    let (status, _, _) = tratar("GET", "/nao-existe", "");
    assert_eq!(status, 404);
    let (status, _, _) = tratar("DELETE", "/api/exemplo", "");
    assert_eq!(status, 405);
    let (status, _, _) = tratar("GET", "/api/analisar", "");
    assert_eq!(status, 405);
}

#[test]
fn grafico_byte_a_byte() {
    let caminho = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/grafico.svg");
    let gravado = std::fs::read_to_string(caminho).expect("assets/grafico.svg existe");
    assert_eq!(gravado, grafico_svg());
}
