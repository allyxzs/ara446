#!/usr/bin/env python3
"""Gera assets/print.png e assets/demo.gif (820x460) do ARA 446 — Moinho.

Cena desenhada com PIL: torre de pedra, pás girando, sacos de farinha
por etapa, canal com comportas e o caderno do moleiro com os
valores-âncora do exemplo embutido. Sem rede, sem fontes externas
(DejaVu do sistema).
"""
import math
import os

from PIL import Image, ImageDraw, ImageFont

RAIZ = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
LARG, ALT = 820, 460

SERIF = "/usr/share/fonts/truetype/dejavu/DejaVuSerif.ttf"
SERIF_B = "/usr/share/fonts/truetype/dejavu/DejaVuSerif-Bold.ttf"
MONO = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"


def fonte(caminho, tamanho):
    return ImageFont.truetype(caminho, tamanho)


CEU_TOPO = (150, 198, 214)
CEU_BASE = (238, 243, 216)
PEDRA = (203, 185, 154)
PEDRA_ESC = (169, 143, 104)
MADEIRA = (110, 74, 42)
MADEIRA_ESC = (74, 50, 32)
TRIGO = (176, 106, 40)
PALHA = (217, 192, 138)
AGUA = (62, 125, 140)
AGUA_CLARA = (191, 227, 234)
PAPEL = (247, 239, 219)
TINTA = (61, 44, 28)
VERMELHO = (156, 61, 30)
VERDE = (77, 124, 58)

# Exemplo embutido (valores-âncora): nome, segundos, percentual
ETAPAS = [
    ("dependencias", 4, 4),
    ("compilar", 58, 58),
    ("lint", 6, 6),
    ("testar", 24, 24),
    ("empacotar", 8, 8),
]


def ceu(d):
    for y in range(ALT):
        t = y / ALT
        cor = tuple(int(CEU_TOPO[i] + (CEU_BASE[i] - CEU_TOPO[i]) * t) for i in range(3))
        d.line([(0, y), (LARG, y)], fill=cor)
    d.ellipse([386, 18, 442, 74], fill=(242, 193, 78), outline=(201, 143, 42), width=3)
    for cx, cy, r in [(90, 52, 26), (126, 44, 32), (164, 54, 24)]:
        d.ellipse([cx - r, cy - r // 2, cx + r, cy + r // 2], fill=(250, 250, 244))


def colinas(d):
    d.ellipse([-160, 300, 520, 520], fill=(169, 185, 110))
    d.ellipse([330, 330, 980, 540], fill=(154, 172, 96))


def moinho(d, angulo):
    cx, base = 212, 392
    # pás (atrás do telhado, na frente do céu)
    eixo = (cx, 128)
    for k in range(4):
        a = math.radians(angulo + 45 + k * 90)
        ponta = (eixo[0] + 118 * math.cos(a), eixo[1] + 118 * math.sin(a))
        d.line([eixo, ponta], fill=MADEIRA, width=9)
        # vela: retângulo ao longo da pá, deslocado para o lado
        perp = a + math.pi / 2
        p1 = (eixo[0] + 34 * math.cos(a), eixo[1] + 34 * math.sin(a))
        p2 = (eixo[0] + 112 * math.cos(a), eixo[1] + 112 * math.sin(a))
        desloc = 34
        vela = [
            p1,
            p2,
            (p2[0] + desloc * math.cos(perp), p2[1] + desloc * math.sin(perp)),
            (p1[0] + desloc * math.cos(perp), p1[1] + desloc * math.sin(perp)),
        ]
        d.polygon(vela, fill=(247, 239, 219), outline=MADEIRA)
        for t in (0.33, 0.66):
            q1 = (p1[0] + (p2[0] - p1[0]) * t, p1[1] + (p2[1] - p1[1]) * t)
            q2 = (q1[0] + desloc * math.cos(perp), q1[1] + desloc * math.sin(perp))
            d.line([q1, q2], fill=(227, 211, 172), width=3)
    # torre de pedra
    d.polygon([(cx - 74, base), (cx + 74, base), (cx + 46, 168), (cx - 46, 168)],
              fill=PEDRA, outline=PEDRA_ESC)
    for i, y in enumerate(range(196, base, 30)):
        meia = 46 + (74 - 46) * (y - 168) / (base - 168)
        d.line([(cx - meia, y), (cx + meia, y)], fill=PEDRA_ESC, width=2)
        for x in range(int(cx - meia) + (18 if i % 2 else 40), int(cx + meia) - 8, 44):
            d.line([(x, y), (x, min(y + 30, base))], fill=PEDRA_ESC, width=2)
    # telhado
    d.polygon([(cx, 96), (cx + 62, 172), (cx - 62, 172)], fill=(138, 74, 42), outline=MADEIRA_ESC)
    for y in range(118, 168, 13):
        meia = 62 * (y - 96) / 76
        d.line([(cx - meia, y), (cx + meia, y)], fill=(122, 62, 34), width=3)
    d.ellipse([eixo[0] - 13, eixo[1] - 13, eixo[0] + 13, eixo[1] + 13],
              fill=MADEIRA_ESC, outline=(46, 31, 18), width=3)
    # janela acesa e porta
    d.rounded_rectangle([cx - 15, 206, cx + 15, 248], radius=13,
                        fill=(242, 193, 78), outline=MADEIRA_ESC, width=4)
    d.line([(cx, 206), (cx, 248)], fill=MADEIRA_ESC, width=3)
    d.rounded_rectangle([cx - 24, base - 78, cx + 24, base], radius=22,
                        fill=MADEIRA, outline=MADEIRA_ESC, width=4)
    for x in range(cx - 12, cx + 20, 12):
        d.line([(x, base - 70), (x, base)], fill=(93, 61, 34), width=3)
    d.ellipse([cx + 10, base - 42, cx + 18, base - 34], fill=(242, 193, 78))


def saco(d, cx, base, largura, altura, rotulo, segundos, gargalo=False):
    enchimento = (240, 217, 174) if gargalo else (240, 224, 184)
    borda = VERMELHO if gargalo else PEDRA_ESC
    topo = base - altura
    meia = largura // 2
    cintura = int(meia * 0.62)
    # corpo de saco: boca estreita, barriga larga, fundo assentado
    d.polygon([(cx - cintura, topo), (cx + cintura, topo),
               (cx + meia, base - 16), (cx + meia - 9, base),
               (cx - meia + 9, base), (cx - meia, base - 16)],
              fill=enchimento, outline=borda, width=3)
    d.line([(cx - cintura, topo + 7), (cx + cintura, topo + 7)], fill=borda, width=2)
    # nó amarrado
    d.polygon([(cx - 13, topo - 13), (cx + 13, topo - 13),
               (cx + 7, topo + 2), (cx - 7, topo + 2)],
              fill=(203, 178, 118), outline=borda, width=2)
    d.text((cx, base - altura // 2), f"{segundos}s", font=fonte(SERIF_B, 15),
           fill=MADEIRA_ESC, anchor="mm")
    d.text((cx, base + 12), rotulo, font=fonte(SERIF, 11), fill=TINTA, anchor="mm")


def sacos(d):
    base = 392
    xs = [52, 128, 212, 300, 376]
    # compilar (gargalo) fica à frente da torre, maior
    for (nome, seg, _pct), cx in zip(ETAPAS, xs):
        altura = 40 + int(74 * seg / 58)
        largura = 52 + int(30 * seg / 58)
        saco(d, cx, base, largura, altura, nome, seg, gargalo=(nome == "compilar"))


def canal(d, deslocamento):
    d.rectangle([0, 414, LARG, ALT], fill=AGUA)
    d.rectangle([0, 410, LARG, 416], fill=MADEIRA)
    for x in range(-60 + deslocamento, LARG, 86):
        d.arc([x, 424, x + 52, 448], start=180, end=360, fill=AGUA_CLARA, width=3)
    # comportas: tábuas cuja altura é o peso da etapa
    ordenadas = sorted(ETAPAS, key=lambda e: -e[1])
    x = 486
    for nome, seg, pct in ordenadas:
        altura = 14 + int(30 * seg / 58)
        largura = 44 + int(22 * seg / 58)
        cor = (156, 74, 42) if pct >= 30 else (122, 86, 54)
        d.rectangle([x, 414 - altura, x + largura, 414], fill=cor, outline=MADEIRA_ESC, width=2)
        for tx in range(x + 10, x + largura - 4, 11):
            d.line([(tx, 414 - altura), (tx, 414)], fill=MADEIRA_ESC, width=2)
        x += largura + 14
    d.rectangle([8, 420, 238, 446], fill=AGUA)
    d.text((16, 433), "canal · comportas = gargalos", font=fonte(SERIF, 13),
           fill=(234, 246, 248), anchor="lm")


def caderno(d):
    x0, y0, x1, y1 = 452, 30, 798, 398
    d.rounded_rectangle([x0 + 5, y0 + 6, x1 + 5, y1 + 6], radius=10, fill=(120, 96, 64))
    d.rounded_rectangle([x0, y0, x1, y1], radius=10, fill=PAPEL, outline=(201, 181, 134), width=2)
    for y in range(y0 + 58, y1 - 8, 27):
        d.line([(x0 + 12, y), (x1 - 12, y)], fill=(217, 201, 163), width=1)
    d.line([(x0 + 34, y0 + 8), (x0 + 34, y1 - 8)], fill=(201, 138, 122), width=2)
    d.text((x0 + 46, y0 + 16), "Caderno do moleiro", font=fonte(SERIF_B, 21), fill=TINTA)
    d.text((x0 + 46, y0 + 42), "build atual · total 104s · cache 80%",
           font=fonte(SERIF, 13), fill=(122, 98, 72))
    y = y0 + 76
    for nome, seg, pct in ETAPAS:
        d.text((x0 + 46, y), nome, font=fonte(MONO, 13), fill=TINTA)
        bx = x0 + 168
        largura = int(84 * seg / 58)
        d.rounded_rectangle([bx, y + 1, bx + max(largura, 5), y + 15], radius=6,
                            fill=VERMELHO if nome == "compilar" else TRIGO)
        d.text((bx + largura + 8, y), f"{seg}s · {pct}%", font=fonte(SERIF_B, 13), fill=TINTA)
        y += 27
    d.text((x0 + 46, y + 4), "Gargalo: compilar, 58% das etapas",
           font=fonte(SERIF_B, 14), fill=VERMELHO)
    d.text((x0 + 46, y + 31), "Regressão: compilar 42s → 58s (+38,1%)",
           font=fonte(SERIF, 13), fill=VERMELHO)
    d.text((x0 + 46, y + 58), "Melhoria: dependencias 18s → 4s (cache)",
           font=fonte(SERIF, 13), fill=VERDE)
    d.text((x0 + 46, y + 85), "34,6 builds/hora · pás: 1 volta / 10,4s",
           font=fonte(SERIF, 13), fill=TINTA)
    # carimbo
    d.rounded_rectangle([x1 - 128, y1 - 46, x1 - 18, y1 - 16], radius=5,
                        outline=VERDE, width=3)
    d.text((x1 - 73, y1 - 31), "MOÍDO", font=fonte(SERIF_B, 15), fill=VERDE, anchor="mm")


def placa(d):
    d.rounded_rectangle([18, 16, 300, 74], radius=8, fill=MADEIRA, outline=MADEIRA_ESC, width=3)
    for y in (35, 55):
        d.line([(22, y), (296, y)], fill=(93, 61, 34), width=2)
    d.text((159, 34), "ARA 446 — Moinho", font=fonte(SERIF_B, 22),
           fill=(247, 239, 219), anchor="mm")
    d.text((159, 60), "o build, moído etapa por etapa", font=fonte(SERIF, 12),
           fill=(236, 217, 174), anchor="mm")


def cena(angulo, deslocamento):
    img = Image.new("RGB", (LARG, ALT), CEU_BASE)
    d = ImageDraw.Draw(img)
    ceu(d)
    colinas(d)
    moinho(d, angulo)
    sacos(d)
    canal(d, deslocamento)
    caderno(d)
    placa(d)
    return img


def main():
    assets = os.path.join(RAIZ, "assets")
    os.makedirs(assets, exist_ok=True)
    print_img = cena(angulo=18, deslocamento=0)
    print_img.save(os.path.join(assets, "print.png"))
    quadros = [cena(angulo=i * 15, deslocamento=(i * 11) % 86) for i in range(24)]
    quadros[0].save(
        os.path.join(assets, "demo.gif"),
        save_all=True,
        append_images=quadros[1:],
        duration=90,
        loop=0,
    )
    print("print.png e demo.gif gerados em", assets)


if __name__ == "__main__":
    main()
