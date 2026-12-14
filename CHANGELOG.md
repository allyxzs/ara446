# Changelog

## 0.1.0 — 2026-12-14

- Primeira versão do ARA 446 — Moinho, perfil de build local a partir
  de logs em Rust sem crates externas.
- Leitura de etapas com duração, marcadores de relógio, Docker
  BuildKit, Gradle, Cargo, totais e resumos de cache; gargalos,
  taxa de cache, tempo fora das etapas e regressões entre execuções
  (limiar de 10% e 1 s). Só lê logs — nunca executa build alheio.
- CLI `demo`/`scan`/`serve`/`grafico`/`help` e API JSON em
  `127.0.0.1:4460` (200/400/404/405).
- Moinho de vento e água: pás girando na velocidade do build, sacos
  de farinha por etapa, canal com comportas-gargalo e caderno do
  moleiro.
- Exemplo embutido determinístico (atual 104 s × anterior 96 s,
  gargalo `compilar` 58%), gráfico SVG gerado pelo código e testes
  de núcleo, formatos, API e gráfico.
