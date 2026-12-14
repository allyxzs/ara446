# ARA 446 — Moinho

![Logo do ARA 446 — Moinho](assets/logo.svg)

**O build, moído etapa por etapa**

![Demonstração do ARA 446 — Moinho: as pás girando, os sacos de farinha por etapa, o canal com comportas e o caderno do moleiro](assets/demo.gif)

Perfil de build **local** a partir de logs, em Rust sem crates
externas. O Moinho lê o texto de um log de build e devolve o que o
log já sabia mas não contava direito: **tempos por etapa, gargalos,
acertos de cache e regressões entre execuções**. Ele **nunca executa
build alheio** — é leitura e conta, 100% na sua máquina: a interface
web escuta só em `127.0.0.1:4460`.

## O que ele mede

- **Etapas com tempo**: cada etapa vira um saco de farinha do tamanho
  do seu tempo, com percentual sobre a soma das etapas. Etapas
  repetidas no log somam.
- **Gargalos**: as etapas ordenadas da mais lenta para a mais rápida —
  as **comportas** do canal. Etapa com 50% ou mais é "comporta quase
  fechada"; 30% ou mais já ganha destaque.
- **Cache**: hits, misses e taxa de acertos, de resumos
  (`cache: 12 hits, 3 misses`), linhas soltas, `CACHED` do Docker,
  `FROM-CACHE`/`UP-TO-DATE` do Gradle e `Fresh` do Cargo. Etapa que
  refez o trabalho (cache miss) levando 10 s ou mais é anotada.
- **Regressões entre execuções**: comparando com o log anterior,
  etapa que piorou **mais de 10% e mais de 1 s** é regressão (ruído
  não conta); o espelho é melhoria. Etapas novas e removidas também
  aparecem, e o total ganha delta em segundos e percentual.
- **Tempo fora das etapas**: total declarado menos a soma das etapas
  (setup, fila, espera de lock). Se as etapas somam *mais* que o
  total, o aviso aponta paralelismo ou log de duas execuções
  misturadas.
- **Ritmo**: média, mediana, builds por hora — e a velocidade das
  pás do moinho, em escala 10× (build de 104 s = uma volta a cada
  10,4 s, limitado a 2–20 s para a animação continuar legível).

## Formatos de log lidos

| Formato | Exemplo |
| --- | --- |
| Etapa com duração | `compilar: 58.0s`, `[etapa] testar: 24s`, `nome took 1m 5s`, `nome demorou 12s`, `nome ... 25.0s`, `nome (8.5s)` |
| Sufixo de cache | `dependencias: 4.0s (cache hit)` / `(cache miss)` |
| Marcadores de relógio | `[00:00:18] compilar`, `[123.4s] testar` (duração = diferença para o marcador seguinte; `fim`/`end` fecha) |
| Docker BuildKit | `#10 [build 3/3] RUN cargo build` + `#10 DONE 47.5s`, `#9 CACHED`, `#10 ERROR …` |
| Gradle | `> Task :compileJava FROM-CACHE`, `> Task :test UP-TO-DATE`, `BUILD SUCCESSFUL in 42s` |
| Cargo | `Compiling foo v0.1.0`, `Fresh baz v0.3.0`, `Finished … in 12.34s`, espera de lock |
| Totais | `total: 104.0s`, `elapsed: 1m44s`, `real 1m44.2s`, `✓ built in 1.23s`, `done in 9s` |
| Cache | `cache: 12 hits, 3 misses`, `cache hits: 7`, linhas `cache hit`/`cache miss` |

Durações aceitas: `90s`, `500ms`, `2min`, `1m23s`, `1h 2m 3.4s`,
`1:23.4` (mm:ss) e `01:02:03` (hh:mm:ss). Códigos ANSI de cor são
removidos antes da leitura. Se o log só declara o total (ex.: Vite),
o perfil é uma etapa só, `build (total)`; se é Cargo sem etapas
nomeadas, a etapa é `compilar (N crates)` com o total.

## O moinho

A interface é um objeto único: um **moinho de vento e água** de
pedra. As **pás giram na velocidade do build** (período = total/10,
em segundos). Cada etapa é um **saco de farinha** encostado na torre,
do tamanho do seu tempo, com carimbo `CACHE`/`MISS` quando o log
disse; o saco do gargalo tem borda vermelha. Embaixo corre o
**canal**, e as **comportas** de tábuas são os gargalos — tábua alta
e avermelhada onde a água represou. À esquerda, o **caderno do
moleiro**, pautado e com margem vermelha, recebe o log atual e o
anterior; os achados voltam anotados à mão, regressões em tinta
vermelha. Fontes do sistema, sem CDN, sem esqueleto genérico.

![Print do moinho com o exemplo embutido](assets/print.png)

## Como rodar

Pré-requisito: Rust estável (`cargo`). Nenhuma crate é baixada.

```sh
bin/ara446 demo                              # demonstração determinística
bin/ara446 scan build.log                    # perfila um log
bin/ara446 scan build.log build-ontem.log    # …e compara (regressões)
bin/ara446 serve                             # moinho em http://127.0.0.1:4460
bin/ara446 grafico                           # regenera assets/grafico.svg
bin/ara446 help
```

Ou via Makefile: `make test`, `make demo`, `make serve`, `make check`.

Para gerar um log aproveitável do seu build, por exemplo:

```sh
cargo build --release 2>&1 | tee build.log     # Cargo
docker build . 2>&1 | tee build.log            # BuildKit (DONE/CACHED)
./gradlew build 2>&1 | tee build.log           # Gradle
{ time make; } 2>&1 | tee build.log            # total via `real …`
```

E o formato mais simples de todos, para qualquer script:

```text
[etapa] dependencias: 4.0s (cache hit)
[etapa] compilar: 58.0s
cache: 12 hits, 3 misses
total: 104.0s
```

## API JSON

Com `bin/ara446 serve` no ar (só `127.0.0.1:4460`):

- `GET /` — o moinho (HTML).
- `GET /api/exemplo` — JSON do exemplo embutido, com comparação.
- `POST /api/analisar` — corpo `{"texto": "<log>", "anterior": "<log>"}`
  (`anterior` opcional) → JSON com `etapas` (nome, segundos,
  percentual, cache), `soma_etapas`, `total_declarado`, `total`,
  `tempo_fora_das_etapas`, `cache` (hits/misses/taxa), `gargalos`,
  `maior_etapa`, `media_segundos`, `mediana_segundos`,
  `builds_por_hora`, `periodo_pas_segundos`, `formatos`, `avisos`,
  `achados` e `comparacao` (deltas por etapa com
  `tipo`: `regressao`/`melhoria`/`nova`/`removida`/`estavel`).
- Corpo inválido, `texto` vazio ou log sem etapas → **400**;
  rota desconhecida → **404**; método errado em rota conhecida →
  **405**. Corpo acima de 2 MiB → 400.

## Exemplo embutido (valores-âncora)

Dois logs fictícios determinísticos do mesmo projeto, atual ×
anterior, usados na demo, na interface e nos testes:

- Atual: 5 etapas somando **100 s**, total declarado **104 s**
  (**4 s** fora das etapas); gargalo **`compilar`, 58 s = 58%**;
  cache **12 hits / 3 misses = 80%**; média **20 s**, mediana
  **8 s**; ritmo **34,615 builds/hora**; pás a cada **10,4 s**.
- Anterior: soma **93 s**, total **96 s**, cache **5/15 ≈ 33,3%**.
- Comparação: total **+8 s (+8,333%)**; **1 regressão**
  (`compilar` 42 s → 58 s, **+16 s, +38,095%**); **1 melhoria**
  (`dependencias` 18 s → 4 s, **−77,778%**, o cache esquentou);
  **1 etapa nova** (`lint`, 6 s); nenhuma removida; `testar`
  estável (25 s → 24 s).

![Gráfico de segundos por etapa, atual × anterior, gerado pelo código](assets/grafico.svg)

## Estrutura

```text
bin/ara446              lançador (release se existir, senão cargo run)
src/nucleo.rs           leitura de logs, perfil, gargalos, cache, comparação
src/exemplo.rs          os dois logs fictícios determinísticos
src/grafico.rs          gera assets/grafico.svg (byte a byte)
src/json.rs             JSON mínimo sem crates (escapar/extrair/serializar)
src/web.rs              servidor 127.0.0.1 + a página do moinho
src/main.rs             CLI demo/scan/serve/grafico/help
tests/integracao.rs     testes de núcleo, formatos, API e gráfico
tools/gerar_assets.py   gera print.png e demo.gif com PIL (820×460)
assets/                 logo.svg, demo.gif, print.png, grafico.svg
```

## Privacidade

- 100% local: sem rede, sem telemetria, sem crates externas — só a
  biblioteca padrão do Rust.
- O servidor escuta apenas em `127.0.0.1:4460`.
- O Moinho **só lê logs**: `scan` lê somente os arquivos que você
  indicar e a API só recebe o texto que você colar. Ele nunca executa
  build, comando ou script citado no log.
- Nada é gravado em disco, exceto o `grafico.svg` quando você pede.
  Logs podem conter caminhos e nomes internos — por isso mesmo eles
  não saem da sua máquina.

## Limitações

- É um leitor de logs, não um profiler de verdade: sem instrumentação
  no build, etapa sem tempo no log continua sem tempo (o Gradle sem
  `--profile`, por exemplo, só entrega `FROM-CACHE`/`UP-TO-DATE` e o
  total; as demais tasks aparecem em `etapas_sem_tempo`).
- Etapas em paralelo somam mais que o relógio de parede; o Moinho
  avisa, mas os percentuais são sobre a soma das etapas, não sobre o
  total.
- Nomes de etapa são texto: `compile` e `compilar` em logs diferentes
  contam como etapas distintas na comparação (uma "nova", outra
  "removida"). Mantenha os nomes estáveis entre execuções.
- Formatos muito fora da tabela (XML do Gradle `--profile`, JSON do
  `cargo --timings`, Chrome trace) não são lidos nesta versão —
  converta para um dos formatos de texto ou cole o log puro.
- Um log com várias execuções concatenadas é lido como uma só
  (etapas de mesmo nome somam). Separe as execuções em arquivos.

## Testes

```sh
cargo test
```

15 testes: durações em vários formatos, valores-âncora do exemplo e
da comparação, limiar de regressão, Docker BuildKit, Gradle, Cargo,
marcadores de relógio, verbos/formatos explícitos, etapas repetidas,
log sem etapas, aviso de paralelismo, JSON com escapes, API
(200/400/404/405) e o `assets/grafico.svg` conferido byte a byte
contra o gerado pelo código. O CI (ubuntu-24.04, Rust estável) roda
os testes, a demo e a conferência do gráfico.

## Licença

MIT © 2026 allyxzs. Veja [LICENSE](LICENSE).
