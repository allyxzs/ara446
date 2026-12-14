//! Servidor local do Moinho: escuta só em 127.0.0.1, sem crates.
//!
//! Rotas:
//! - `GET /`              → o moinho (HTML)
//! - `GET /api/exemplo`   → JSON do exemplo embutido (com comparação)
//! - `POST /api/analisar` → `{"texto": "...", "anterior": "..."}` → JSON
//! - demais caminhos 404; método errado numa rota conhecida 405;
//!   corpo inválido/sem etapas 400.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

use crate::exemplo::{LOG_ANTERIOR, LOG_ATUAL};
use crate::json::{campo_texto, erro_json, perfil_json};
use crate::nucleo::{comparar, parse_log};

pub const PORTA_PADRAO: u16 = 4460;
const LIMITE_CORPO: usize = 2 * 1024 * 1024;

/// Trata uma requisição e devolve (status, content-type, corpo).
/// Separado do socket para os testes chamarem direto.
pub fn tratar(metodo: &str, caminho: &str, corpo: &str) -> (u16, &'static str, String) {
    let caminho = caminho.split('?').next().unwrap_or(caminho);
    match (metodo, caminho) {
        ("GET", "/") => (200, "text/html; charset=utf-8", PAGINA.to_string()),
        ("GET", "/api/exemplo") => {
            let atual = parse_log(LOG_ATUAL).expect("exemplo atual válido");
            let anterior = parse_log(LOG_ANTERIOR).expect("exemplo anterior válido");
            let comp = comparar(&anterior, &atual);
            (200, "application/json; charset=utf-8", perfil_json(&atual, Some(&comp)))
        }
        ("POST", "/api/analisar") => {
            let texto = match campo_texto(corpo, "texto") {
                Some(t) if !t.trim().is_empty() => t,
                _ => {
                    return (
                        400,
                        "application/json; charset=utf-8",
                        erro_json("campo \"texto\" ausente ou vazio: cole o log do build"),
                    )
                }
            };
            let atual = match parse_log(&texto) {
                Ok(p) => p,
                Err(e) => return (400, "application/json; charset=utf-8", erro_json(&e)),
            };
            let comp = match campo_texto(corpo, "anterior") {
                Some(antes_txt) if !antes_txt.trim().is_empty() => match parse_log(&antes_txt) {
                    Ok(antes) => Some(comparar(&antes, &atual)),
                    Err(e) => {
                        return (
                            400,
                            "application/json; charset=utf-8",
                            erro_json(&format!("log anterior: {}", e)),
                        )
                    }
                },
                _ => None,
            };
            (
                200,
                "application/json; charset=utf-8",
                perfil_json(&atual, comp.as_ref()),
            )
        }
        (_, "/") | (_, "/api/exemplo") | (_, "/api/analisar") => (
            405,
            "application/json; charset=utf-8",
            erro_json("método não permitido nesta rota"),
        ),
        _ => (
            404,
            "application/json; charset=utf-8",
            erro_json("rota não encontrada no moinho"),
        ),
    }
}

pub fn servir(porta: u16) -> std::io::Result<()> {
    let ouvinte = TcpListener::bind(("127.0.0.1", porta))?;
    println!("ARA 446 — Moinho moendo em http://127.0.0.1:{}", porta);
    println!("Só local: cole um log de build e veja onde a água represou. Ctrl+C para parar.");
    for fluxo in ouvinte.incoming() {
        match fluxo {
            Ok(mut s) => {
                std::thread::spawn(move || {
                    let _ = atender(&mut s);
                });
            }
            Err(_) => continue,
        }
    }
    Ok(())
}

fn atender(fluxo: &mut TcpStream) -> std::io::Result<()> {
    let mut buf = Vec::with_capacity(8192);
    let mut pedaco = [0u8; 8192];
    let cabecalho_fim;
    loop {
        let n = fluxo.read(&mut pedaco)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&pedaco[..n]);
        if let Some(pos) = encontrar(&buf, b"\r\n\r\n") {
            cabecalho_fim = pos + 4;
            break;
        }
        if buf.len() > 64 * 1024 {
            return responder(fluxo, 400, "application/json; charset=utf-8", &erro_json("cabeçalho grande demais"));
        }
    }
    let cabecalho = String::from_utf8_lossy(&buf[..cabecalho_fim]).to_string();
    let mut linhas = cabecalho.lines();
    let primeira = linhas.next().unwrap_or("");
    let mut partes = primeira.split_whitespace();
    let metodo = partes.next().unwrap_or("").to_string();
    let caminho = partes.next().unwrap_or("/").to_string();
    let mut tamanho = 0usize;
    for linha in linhas {
        let lower = linha.to_lowercase();
        if let Some(v) = lower.strip_prefix("content-length:") {
            tamanho = v.trim().parse().unwrap_or(0);
        }
    }
    if tamanho > LIMITE_CORPO {
        return responder(fluxo, 400, "application/json; charset=utf-8", &erro_json("log grande demais (limite de 2 MiB)"));
    }
    let mut corpo = buf[cabecalho_fim..].to_vec();
    while corpo.len() < tamanho {
        let n = fluxo.read(&mut pedaco)?;
        if n == 0 {
            break;
        }
        corpo.extend_from_slice(&pedaco[..n]);
    }
    corpo.truncate(tamanho);
    let corpo_txt = String::from_utf8_lossy(&corpo).to_string();
    let (status, tipo, resposta) = tratar(&metodo, &caminho, &corpo_txt);
    responder(fluxo, status, tipo, &resposta)
}

fn encontrar(buf: &[u8], agulha: &[u8]) -> Option<usize> {
    buf.windows(agulha.len()).position(|j| j == agulha)
}

fn responder(fluxo: &mut TcpStream, status: u16, tipo: &str, corpo: &str) -> std::io::Result<()> {
    let razao = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "OK",
    };
    let resposta = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
        status,
        razao,
        tipo,
        corpo.len(),
        corpo
    );
    fluxo.write_all(resposta.as_bytes())?;
    fluxo.flush()
}

/// A página do moinho: torre de pedra, pás girando na velocidade do
/// build, canal com comportas (gargalos), sacos de farinha por etapa
/// e o caderno do moleiro. Fontes do sistema, sem CDN.
pub const PAGINA: &str = r##"<!DOCTYPE html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ARA 446 — Moinho · perfil de build a partir de logs</title>
<style>
  :root{
    --ceu:#bfe0e8; --ceu2:#eef3d8; --pedra:#cbb99a; --pedra2:#a98f68;
    --madeira:#6e4a2a; --madeira2:#4a3220; --trigo:#b06a28; --palha:#d9c08a;
    --agua:#3e7d8c; --agua2:#bfe3ea; --papel:#f7efdb; --tinta:#3d2c1c;
    --vermelho:#9c3d1e; --verde:#4d7c3a; --giro:10.4s;
  }
  *{box-sizing:border-box}
  body{margin:0;font-family:Georgia,'Times New Roman',serif;color:var(--tinta);
    background:linear-gradient(var(--ceu),var(--ceu2) 340px,#d8cf9e 341px,#c9bd85)}
  header{text-align:center;padding:18px 12px 2px}
  .placa{display:inline-block;background:repeating-linear-gradient(0deg,#7a5636 0 26px,#6e4a2a 26px 28px);
    color:#f7efdb;border:3px solid var(--madeira2);border-radius:8px;padding:10px 34px;
    box-shadow:0 4px 0 rgba(74,50,32,.45)}
  .placa h1{margin:0;font-size:30px;letter-spacing:1px}
  .placa p{margin:2px 0 0;font-style:italic;color:#ecd9ae}
  main{max-width:1180px;margin:0 auto;padding:14px 14px 30px;
    display:grid;grid-template-columns:400px 1fr;gap:18px;align-items:start}
  @media (max-width:880px){main{grid-template-columns:1fr}}
  /* ---------- caderno do moleiro ---------- */
  .caderno{background:var(--papel);border:1px solid #c9b586;border-radius:4px 14px 14px 4px;
    box-shadow:4px 6px 14px rgba(74,50,32,.35);padding:16px 18px 16px 44px;position:relative;
    background-image:repeating-linear-gradient(0deg,transparent 0 27px,#d9c9a3 27px 28px)}
  .caderno::before{content:"";position:absolute;left:30px;top:0;bottom:0;width:2px;background:#c98a7a}
  .caderno h2{margin:0 0 4px;font-size:20px}
  .caderno label{display:block;font-style:italic;margin:12px 0 4px}
  .caderno textarea{width:100%;height:128px;resize:vertical;background:rgba(255,252,240,.75);
    border:1px solid #c9b586;border-radius:4px;padding:8px;
    font-family:ui-monospace,Menlo,Consolas,monospace;font-size:12px;color:var(--tinta)}
  .caderno textarea#anterior{height:86px}
  .botoes{display:flex;gap:8px;flex-wrap:wrap;margin-top:12px}
  button{font-family:inherit;font-size:15px;cursor:pointer;border-radius:6px;
    border:2px solid var(--madeira2);padding:7px 16px;background:var(--trigo);color:#fff8ea;
    box-shadow:0 3px 0 var(--madeira2)}
  button:active{transform:translateY(2px);box-shadow:0 1px 0 var(--madeira2)}
  button.secundario{background:#efe3c2;color:var(--madeira2)}
  #erro{display:none;margin-top:10px;color:var(--vermelho);font-weight:bold}
  #achados{margin:14px 0 0;padding-left:18px;line-height:1.45}
  #achados li{margin-bottom:6px}
  #comparacao{margin-top:12px;line-height:1.5}
  #comparacao .regressao{color:var(--vermelho);font-weight:bold}
  #comparacao .melhoria{color:var(--verde);font-weight:bold}
  .nota{font-size:13px;font-style:italic;color:#7a6248;margin-top:14px;line-height:1.45}
  /* ---------- cena do moinho ---------- */
  .cena{position:relative;min-height:760px}
  .colina{position:absolute;left:-30px;right:-30px;bottom:96px;height:120px;
    background:#a9b96e;border-radius:50% 50% 0 0/100% 100% 0 0}
  .torre{position:absolute;left:50%;bottom:104px;width:190px;height:330px;margin-left:-95px;
    background:
      repeating-linear-gradient(0deg,transparent 0 30px,rgba(74,50,32,.28) 30px 32px),
      repeating-linear-gradient(90deg,transparent 0 44px,rgba(74,50,32,.18) 44px 46px),
      linear-gradient(90deg,var(--pedra2),var(--pedra) 45%,#e2d2ae 60%,var(--pedra2));
    clip-path:polygon(16% 0,84% 0,100% 100%,0 100%)}
  .telhado{position:absolute;left:50%;bottom:428px;width:230px;height:86px;margin-left:-115px;
    background:repeating-linear-gradient(0deg,#8a4a2a 0 12px,#7a3e22 12px 14px);
    clip-path:polygon(50% 0,100% 100%,0 100%)}
  .janela{position:absolute;left:50%;bottom:330px;width:34px;height:46px;margin-left:-17px;
    background:#f2c14e;border:4px solid var(--madeira2);border-radius:16px 16px 3px 3px;
    box-shadow:inset 0 0 0 2px #c98f2a}
  .porta{position:absolute;left:50%;bottom:104px;width:52px;height:86px;margin-left:-26px;
    background:repeating-linear-gradient(90deg,#6e4a2a 0 12px,#5d3d22 12px 14px);
    border:4px solid var(--madeira2);border-bottom:none;border-radius:26px 26px 0 0}
  .eixo{position:absolute;left:50%;bottom:452px;width:26px;height:26px;margin-left:-13px;
    background:var(--madeira2);border-radius:50%;border:4px solid #2e1f12;z-index:3}
  .pas{position:absolute;left:50%;bottom:452px;width:0;height:0;z-index:2;
    animation:girar var(--giro) linear infinite}
  @keyframes girar{to{transform:rotate(360deg)}}
  .pa{position:absolute;left:-9px;bottom:0;width:18px;height:196px;transform-origin:50% 100%;
    background:var(--madeira)}
  .pa .vela{position:absolute;left:18px;top:14px;width:56px;height:150px;
    background:repeating-linear-gradient(0deg,rgba(247,239,219,.92) 0 18px,#e3d3ac 18px 20px);
    border:3px solid var(--madeira);border-left:none}
  .pa:nth-child(1){transform:rotate(18deg)}
  .pa:nth-child(2){transform:rotate(108deg)}
  .pa:nth-child(3){transform:rotate(198deg)}
  .pa:nth-child(4){transform:rotate(288deg)}
  .quadro{position:relative;z-index:4;margin:8px auto 0;max-width:640px;text-align:center;
    background:repeating-linear-gradient(0deg,#7a5636 0 24px,#6e4a2a 24px 26px);
    border:3px solid var(--madeira2);border-radius:8px;color:#f7efdb;padding:10px 14px;
    box-shadow:0 4px 0 rgba(74,50,32,.45)}
  .quadro b{font-size:21px}
  .quadro span{display:inline-block;margin:2px 10px}
  .quadro small{display:block;color:#ecd9ae;font-style:italic;margin-top:3px}
  /* sacos de farinha */
  .sacos{position:relative;z-index:4;display:flex;align-items:flex-end;gap:14px;flex-wrap:wrap;
    justify-content:center;margin-top:336px;padding:0 8px}
  .saco{text-align:center}
  .saco .corpo{margin:0 auto;background:linear-gradient(90deg,#d9c08a,#f0e0b8 55%,#cbb276);
    border:2px solid #a98f68;border-radius:46% 46% 14px 14px/30% 30% 14px 14px;position:relative;
    display:flex;align-items:center;justify-content:center;color:var(--madeira2);font-weight:bold}
  .saco .corpo::before{content:"";position:absolute;top:-11px;left:50%;width:22px;height:12px;
    margin-left:-11px;background:#cbb276;border:2px solid #a98f68;border-radius:6px 6px 0 0}
  .saco .rotulo{display:block;margin-top:6px;font-size:13px;line-height:1.3}
  .saco .carimbo{display:inline-block;font-size:11px;font-weight:bold;letter-spacing:1px;
    border:2px solid;border-radius:4px;padding:0 5px;transform:rotate(-4deg)}
  .carimbo.hit{color:var(--verde);border-color:var(--verde)}
  .carimbo.miss{color:var(--vermelho);border-color:var(--vermelho)}
  .saco.gargalo .corpo{border-color:var(--vermelho);background:linear-gradient(90deg,#e0b48a,#f4d9ae 55%,#d09a68)}
  /* canal e comportas */
  .canal{position:relative;z-index:4;margin-top:16px;background:var(--agua);
    border-top:6px solid var(--madeira);border-bottom:6px solid var(--madeira);
    padding:10px 12px 12px;color:#eaf6f8;overflow:hidden}
  .canal::before{content:"";position:absolute;inset:0;opacity:.5;
    background:repeating-linear-gradient(90deg,transparent 0 34px,var(--agua2) 34px 52px,transparent 52px 86px);
    animation:corrente 2.6s linear infinite}
  @keyframes corrente{to{transform:translateX(86px)}}
  .canal h3{position:relative;margin:0 0 8px;font-size:16px;color:#eaf6f8}
  .comportas{position:relative;display:flex;gap:10px;align-items:flex-end;flex-wrap:wrap}
  .comporta{text-align:center;font-size:12px}
  .comporta .tabuas{margin:0 auto;background:repeating-linear-gradient(90deg,#7a5636 0 10px,#5d3d22 10px 12px);
    border:2px solid var(--madeira2);border-radius:3px 3px 0 0}
  .comporta.fechada .tabuas{background:repeating-linear-gradient(90deg,#9c4a2a 0 10px,#7a3e22 10px 12px)}
  footer{text-align:center;font-style:italic;color:#5d4a33;padding:0 12px 26px;font-size:14px}
</style>
</head>
<body>
<header>
  <div class="placa">
    <h1>ARA 446 — Moinho</h1>
    <p>O build, moído etapa por etapa</p>
  </div>
</header>
<main>
  <section class="caderno" aria-label="Caderno do moleiro">
    <h2>Caderno do moleiro</h2>
    <p style="margin:0">Cole o log do build. O Moinho só lê o texto —
    nunca executa build alheio, e nada sai desta máquina.</p>
    <label for="log">Log do build atual</label>
    <textarea id="log" spellcheck="false" placeholder="[etapa] compilar: 58.0s&#10;cache: 12 hits, 3 misses&#10;total: 104.0s"></textarea>
    <label for="anterior">Log anterior (opcional, para caçar regressões)</label>
    <textarea id="anterior" spellcheck="false" placeholder="Cole a execução passada para comparar…"></textarea>
    <div class="botoes">
      <button id="moer" type="button">Moer o log</button>
      <button id="exemplo" type="button" class="secundario">Exemplo embutido</button>
      <button id="limpar" type="button" class="secundario">Limpar</button>
    </div>
    <p id="erro" role="alert"></p>
    <ul id="achados"></ul>
    <div id="comparacao"></div>
    <p class="nota">Formatos lidos: etapas com duração
    (<code>nome: 12.3s</code>, <code>nome took 1m 5s</code>), marcadores de
    relógio (<code>[00:01:23] compilar</code>), Docker BuildKit
    (<code>#12 DONE 4.5s</code>, <code>CACHED</code>), Gradle
    (<code>FROM-CACHE</code>, <code>BUILD SUCCESSFUL in 42s</code>), Cargo
    (<code>Compiling</code>/<code>Fresh</code>/<code>Finished in</code>) e
    resumos de cache (<code>cache: 12 hits, 3 misses</code>).</p>
  </section>

  <section class="cena" aria-label="O moinho">
    <div class="quadro" id="quadro"><b>…</b></div>
    <div class="colina"></div>
    <div class="torre"></div>
    <div class="telhado"></div>
    <div class="janela"></div>
    <div class="porta"></div>
    <div class="pas" id="pas" aria-hidden="true">
      <div class="pa"><div class="vela"></div></div>
      <div class="pa"><div class="vela"></div></div>
      <div class="pa"><div class="vela"></div></div>
      <div class="pa"><div class="vela"></div></div>
    </div>
    <div class="eixo"></div>
    <div class="sacos" id="sacos"></div>
    <div class="canal">
      <h3>Canal — as comportas são os gargalos (tábua alta = etapa pesada)</h3>
      <div class="comportas" id="comportas"></div>
    </div>
  </section>
</main>
<footer>ARA 446 · 100% local em 127.0.0.1:4460 · Rust sem crates · as pás giram
na velocidade do build (escala 10×: build de 104s = uma volta a cada 10,4s)</footer>
<script>
"use strict";
const $ = id => document.getElementById(id);
const esc = s => String(s).replace(/[&<>"']/g, c =>
  ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));
const fmt = v => (Math.round(v * 10) / 10).toString().replace(".", ",");

function mostrar(d) {
  document.documentElement.style.setProperty("--giro", d.periodo_pas_segundos + "s");
  const cache = d.cache.taxa_percentual === null ? "sem dados"
    : fmt(d.cache.taxa_percentual) + "% (" + d.cache.hits + " hits, " + d.cache.misses + " misses)";
  $("quadro").innerHTML =
    "<span>total <b>" + fmt(d.total) + "s</b></span>" +
    "<span>gargalo <b>" + esc(d.maior_etapa || "—") + "</b></span>" +
    "<span>cache <b>" + esc(cache) + "</b></span>" +
    "<span><b>" + fmt(d.builds_por_hora) + "</b> builds/hora</span>" +
    "<small>soma das etapas " + fmt(d.soma_etapas) + "s · fora das etapas " +
    fmt(d.tempo_fora_das_etapas) + "s · mediana " + fmt(d.mediana_segundos) +
    "s · pás: uma volta a cada " + fmt(d.periodo_pas_segundos) + "s</small>";

  const maior = Math.max.apply(null, d.etapas.map(e => e.segundos).concat([1]));
  $("sacos").innerHTML = d.etapas.map(e => {
    const h = 44 + Math.round(96 * e.segundos / maior);
    const w = 64 + Math.round(38 * e.segundos / maior);
    const carimbo = e.cache ? '<span class="carimbo ' + e.cache + '">' +
      (e.cache === "hit" ? "CACHE" : "MISS") + "</span>" : "";
    return '<div class="saco' + (e.nome === d.maior_etapa ? " gargalo" : "") + '">' +
      '<div class="corpo" style="width:' + w + "px;height:" + h + 'px">' + fmt(e.segundos) + "s</div>" +
      '<span class="rotulo">' + esc(e.nome) + "<br>" + fmt(e.percentual) + "% " + carimbo + "</span></div>";
  }).join("");

  const ordenadas = d.etapas.slice().sort((a, b) => b.segundos - a.segundos);
  $("comportas").innerHTML = ordenadas.map(e => {
    const h = 16 + Math.round(74 * e.segundos / maior);
    const w = 46 + Math.round(30 * e.segundos / maior);
    return '<div class="comporta' + (e.percentual >= 30 ? " fechada" : "") + '">' +
      '<div class="tabuas" style="width:' + w + "px;height:" + h + 'px"></div>' +
      esc(e.nome) + "<br>" + fmt(e.percentual) + "%</div>";
  }).join("");

  const itens = (d.achados || []).concat(d.avisos || []);
  $("achados").innerHTML = itens.map(a => "<li>" + esc(a) + "</li>").join("");

  const c = d.comparacao;
  if (!c) { $("comparacao").innerHTML = ""; return; }
  const sinal = v => (v > 0 ? "+" : "") + fmt(v);
  let html = "<p><strong>Contra a execução anterior:</strong> total " +
    fmt(c.total_antes) + "s → " + fmt(c.total_agora) + "s (" +
    sinal(c.delta_segundos) + "s, " + sinal(c.delta_percentual) + "%).</p>";
  for (const e of c.etapas) {
    if (e.tipo === "regressao")
      html += '<p class="regressao">Regressão: ' + esc(e.nome) + " " + fmt(e.antes) +
        "s → " + fmt(e.agora) + "s (" + sinal(e.delta_segundos) + "s, " +
        sinal(e.delta_percentual) + "%)</p>";
    else if (e.tipo === "melhoria")
      html += '<p class="melhoria">Melhoria: ' + esc(e.nome) + " " + fmt(e.antes) +
        "s → " + fmt(e.agora) + "s (" + sinal(e.delta_segundos) + "s, " +
        sinal(e.delta_percentual) + "%)</p>";
    else if (e.tipo === "nova")
      html += "<p>Etapa nova: " + esc(e.nome) + " (" + fmt(e.agora) + "s)</p>";
    else if (e.tipo === "removida")
      html += "<p>Etapa removida: " + esc(e.nome) + " (era " + fmt(e.antes) + "s)</p>";
  }
  $("comparacao").innerHTML = html;
}

function falhar(msg) {
  $("erro").textContent = msg;
  $("erro").style.display = "block";
}
function limparErro() { $("erro").style.display = "none"; }

async function exemplo() {
  limparErro();
  const r = await fetch("/api/exemplo");
  mostrar(await r.json());
}
async function moer() {
  limparErro();
  const corpo = { texto: $("log").value, anterior: $("anterior").value };
  const r = await fetch("/api/analisar", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(corpo)
  });
  const d = await r.json();
  if (!r.ok) { falhar(d.erro || ("erro " + r.status)); return; }
  mostrar(d);
}
$("moer").addEventListener("click", moer);
$("exemplo").addEventListener("click", exemplo);
$("limpar").addEventListener("click", () => {
  $("log").value = ""; $("anterior").value = ""; limparErro();
});
exemplo();
</script>
</body>
</html>
"##;
