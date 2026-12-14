"""MAXDEV MOD - grava as falas da Central e do Radar com uma voz natural, sem internet.

Listas: tools/central/falas.json -> ui/public/central/voz/<clip>.ogg
        tools/central/falas_radar.json -> ui/public/radar/voz/<clip>.ogg
Voz: Piper com pt_BR-cadu-medium (CC0 em toda a cadeia: dataset CC0, base rdh CC0; ver VOZ_MODEL_CARD.txt). O Piper e a
voz ficam fora do repositorio, em Documents/MaxDevMod/ferramentas/piper (venv e voz/). Uso: gerar_falas.bat.
So grava o que falta ou mudou (o texto de cada clip fica em <pasta>/falas.gravadas.json).
"""

import io
import json
import sys
import wave
from pathlib import Path

import numpy as np
import soundfile as sf
from piper import PiperVoice, SynthesisConfig

AQUI = Path(__file__).resolve().parent
RAIZ = AQUI.parent.parent
FERRAMENTA = RAIZ.parent / "ferramentas" / "piper"
MODELO = FERRAMENTA / "voz" / "pt_BR-cadu-medium.onnx"
LISTAS = [
    (AQUI / "falas.json", RAIZ / "ui" / "public" / "central" / "voz"),
    (AQUI / "falas_radar.json", RAIZ / "ui" / "public" / "radar" / "voz"),
]
CREDITOS = """Falas gravadas offline com o Piper (https://github.com/OHF-Voice/piper1-gpl) e a voz pt_BR-cadu-medium
(https://huggingface.co/rhasspy/piper-voices, pt/pt_BR/cadu/medium).
Licenca: dataset CC0 (https://github.com/OHF-Voice/voice-datasets), base rdh CC0 (toda a cadeia de treino CC0,
ver docs/COMMERCIAL_USE.md do Piper). O cartao da voz esta em VOZ_MODEL_CARD.txt.
Regravar: tools/central/gerar_falas.bat.
"""


def gravar(voz: PiperVoice, config: SynthesisConfig, texto: str, destino: Path) -> None:
    buf = io.BytesIO()
    with wave.open(buf, "wb") as arq:
        voz.synthesize_wav(texto, arq, syn_config=config)
    buf.seek(0)
    with wave.open(buf, "rb") as arq:
        taxa = arq.getframerate()
        som = np.frombuffer(arq.readframes(arq.getnframes()), dtype=np.int16).astype(np.float32) / 32768
    # Tira o silencio das pontas (deixa 60 ms), para a fala entrar logo depois do sinal.
    alto = np.nonzero(np.abs(som) > 0.01)[0]
    if alto.size:
        folga = int(taxa * 0.06)
        som = som[max(0, alto[0] - folga) : min(som.size, alto[-1] + folga)]
    sf.write(str(destino), som, taxa, format="OGG", subtype="VORBIS")


def main() -> int:
    voz = PiperVoice.load(str(MODELO))
    # Um pouco mais devagar que o padrao, como uma central falando.
    config = SynthesisConfig(length_scale=1.08, noise_scale=0.5, noise_w_scale=0.333)
    total = 0
    for lista, saida in LISTAS:
        falas = json.loads(lista.read_text(encoding="utf-8"))
        saida.mkdir(parents=True, exist_ok=True)
        feito_arq = saida / "falas.gravadas.json"
        feito = json.loads(feito_arq.read_text(encoding="utf-8")) if feito_arq.exists() else {}
        for clip, texto in falas.items():
            ogg = saida / f"{clip}.ogg"
            if ogg.exists() and feito.get(clip) == texto:
                continue
            gravar(voz, config, texto, ogg)
            feito[clip] = texto
            total += 1
            print(f"gravada: {saida.parent.name}/{clip}")
        for velho in [c for c in feito if c not in falas]:
            (saida / f"{velho}.ogg").unlink(missing_ok=True)
            del feito[velho]
            print(f"removida: {saida.parent.name}/{velho}")
        for wav in saida.glob("*.wav"):
            wav.unlink()
        feito_arq.write_text(json.dumps(feito, ensure_ascii=False, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        (saida / "CREDITOS.txt").write_text(CREDITOS, encoding="utf-8")
        card = FERRAMENTA / "voz" / "MODEL_CARD"
        if card.exists():
            (saida / "VOZ_MODEL_CARD.txt").write_text(card.read_text(encoding="utf-8"), encoding="utf-8")
    print(f"FIM OK: {total} gravadas")
    return 0


if __name__ == "__main__":
    sys.exit(main())
