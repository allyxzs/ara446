//! `assets/grafico.svg`: sacos de farinha por etapa — atual × anterior,
//! gerado pelo código a partir do exemplo embutido (byte a byte).

use crate::exemplo::{LOG_ANTERIOR, LOG_ATUAL};
use crate::json::escapar;
use crate::nucleo::{fmt_seg, parse_log};

fn esc(s: &str) -> String {
    escapar(s).replace('<', "&lt;").replace('>', "&gt;")
}

pub fn grafico_svg() -> String {
    let atual = parse_log(LOG_ATUAL).expect("exemplo atual válido");
    let anterior = parse_log(LOG_ANTERIOR).expect("exemplo anterior válido");

    // Ordem: gargalos do atual primeiro; removidas no fim.
    let mut nomes: Vec<String> = atual
        .gargalos()
        .iter()
        .map(|e| e.nome.clone())
        .collect();
    for e in &anterior.etapas {
        if !nomes.contains(&e.nome) {
            nomes.push(e.nome.clone());
        }
    }
    let maximo = atual
        .etapas
        .iter()
        .chain(anterior.etapas.iter())
        .map(|e| e.segundos)
        .fold(1.0f64, f64::max);

    let largura = 820;
    let altura = 460;
    let x0 = 170.0;
    let x1 = 720.0;
    let y_topo = 108.0;
    let passo = 62.0;

    let mut s = String::new();
    s.push_str(&format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{}\" height=\"{}\" viewBox=\"0 0 {} {}\">\n",
        largura, altura, largura, altura
    ));
    s.push_str("<rect width=\"820\" height=\"460\" fill=\"#f3e9d2\"/>\n");
    // Canal de água no rodapé.
    s.push_str("<rect x=\"0\" y=\"428\" width=\"820\" height=\"32\" fill=\"#3e7d8c\"/>\n");
    for i in 0..16 {
        let x = 14 + i * 52;
        s.push_str(&format!(
            "<path d=\"M{} 444 q13 -7 26 0 q13 7 26 0\" fill=\"none\" stroke=\"#bfe3ea\" stroke-width=\"2.5\"/>\n",
            x
        ));
    }
    s.push_str("<text x=\"36\" y=\"52\" font-family=\"Georgia,serif\" font-size=\"27\" font-weight=\"bold\" fill=\"#4a3220\">ARA 446 — Moinho</text>\n");
    s.push_str("<text x=\"36\" y=\"78\" font-family=\"Georgia,serif\" font-size=\"15\" fill=\"#6b4e33\">Segundos por etapa do build: atual (trigo) × anterior (palha)</text>\n");
    // Legenda
    s.push_str("<rect x=\"560\" y=\"34\" width=\"18\" height=\"12\" fill=\"#b06a28\"/>\n");
    s.push_str("<text x=\"584\" y=\"45\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#4a3220\">atual · total 104s</text>\n");
    s.push_str("<rect x=\"560\" y=\"54\" width=\"18\" height=\"12\" fill=\"#d9c08a\"/>\n");
    s.push_str("<text x=\"584\" y=\"65\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#4a3220\">anterior · total 96s</text>\n");

    for (i, nome) in nomes.iter().enumerate() {
        let y = y_topo + i as f64 * passo;
        let seg_atual = atual
            .etapas
            .iter()
            .find(|e| &e.nome == nome)
            .map(|e| e.segundos);
        let seg_antes = anterior
            .etapas
            .iter()
            .find(|e| &e.nome == nome)
            .map(|e| e.segundos);
        s.push_str(&format!(
            "<text x=\"{:.0}\" y=\"{:.0}\" text-anchor=\"end\" font-family=\"Georgia,serif\" font-size=\"15\" fill=\"#4a3220\">{}</text>\n",
            x0 - 12.0,
            y + 24.0,
            esc(nome)
        ));
        if let Some(seg) = seg_antes {
            let w = (x1 - x0) * seg / maximo;
            s.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"13\" rx=\"6\" fill=\"#d9c08a\"/>\n",
                x0, y, w
            ));
            s.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Georgia,serif\" font-size=\"12\" fill=\"#8a6d3b\">{}s</text>\n",
                x0 + w + 7.0,
                y + 11.0,
                fmt_seg(seg)
            ));
        }
        if let Some(seg) = seg_atual {
            let w = (x1 - x0) * seg / maximo;
            let cor = if nome == "compilar" { "#9c3d1e" } else { "#b06a28" };
            s.push_str(&format!(
                "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"17\" rx=\"8\" fill=\"{}\"/>\n",
                x0,
                y + 17.0,
                w,
                cor
            ));
            s.push_str(&format!(
                "<text x=\"{:.1}\" y=\"{:.1}\" font-family=\"Georgia,serif\" font-size=\"13\" font-weight=\"bold\" fill=\"#4a3220\">{}s</text>\n",
                x0 + w + 7.0,
                y + 31.0,
                fmt_seg(seg)
            ));
        } else {
            s.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.0}\" font-family=\"Georgia,serif\" font-size=\"12\" font-style=\"italic\" fill=\"#8a6d3b\">etapa removida</text>\n",
                x0 + 4.0,
                y + 30.0
            ));
        }
        if seg_antes.is_none() && seg_atual.is_some() {
            s.push_str(&format!(
                "<text x=\"{:.0}\" y=\"{:.0}\" font-family=\"Georgia,serif\" font-size=\"12\" font-style=\"italic\" fill=\"#8a6d3b\">etapa nova</text>\n",
                x0 + 4.0,
                y + 11.0
            ));
        }
    }
    s.push_str("<text x=\"36\" y=\"418\" font-family=\"Georgia,serif\" font-size=\"13\" fill=\"#6b4e33\">Gargalo: compilar, 58s (58% das etapas) · cache 80% · regressão de +16s (+38,1%)</text>\n");
    s.push_str("</svg>\n");
    s
}
