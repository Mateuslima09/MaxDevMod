"""
Configurador ao vivo da Mangueira de Ar 3D (MaxDevMod - ETS2/ATS)
Atualiza mangueira-ar.txt em tempo real enquanto o jogo está aberto.
"""
import os
import sys
from PySide6.QtCore import Qt
from PySide6.QtGui import QFont
from PySide6.QtWidgets import (
    QApplication,
    QCheckBox,
    QComboBox,
    QFrame,
    QGridLayout,
    QGroupBox,
    QHBoxLayout,
    QLabel,
    QPushButton,
    QScrollArea,
    QSlider,
    QVBoxLayout,
    QWidget,
)

DOCS = os.path.join(os.path.expanduser("~"), "Documents")
CANDIDATE_DIRS = [
    os.path.join(DOCS, "MaxDevMod", "ets2"),
    os.path.join(DOCS, "MaxDevMod", "ats"),
]

DEFAULTS = {
    "on": 1,
    "show_hud": 1,
    "base_x": 0.34,
    "base_y": -0.44,
    "base_z": -0.52,
    "gun_x": 0.18,
    "gun_y": -0.34,
    "gun_z": -0.50,
    "gun_yaw": -15.0,
    "gun_pitch": 0.0,
    "scale": 1.0,
    "flip": 0,
    "key_grab": 0x45,    # E
    "key_blow": 0x01,    # Mouse Esq
    "key_aim": 0x02,     # Mouse Dir
    "key_edit": 0x78,    # F9
    "key_toggle": 0x79,  # F10
}

KEY_CHOICES = [
    ("Botão Esquerdo (Mouse)", 0x01),
    ("Botão Direito (Mouse)", 0x02),
    ("Botão do Meio (Mouse)", 0x04),
    ("Mouse 4 (Lateral)", 0x05),
    ("Mouse 5 (Lateral)", 0x06),
    ("E", 0x45),
    ("G", 0x47),
    ("H", 0x48),
    ("J", 0x4A),
    ("K", 0x4B),
    ("L", 0x4C),
    ("M", 0x4D),
    ("N", 0x4E),
    ("O", 0x4F),
    ("P", 0x50),
    ("Q", 0x51),
    ("R", 0x52),
    ("T", 0x54),
    ("U", 0x55),
    ("V", 0x56),
    ("X", 0x58),
    ("Y", 0x59),
    ("Z", 0x5A),
    ("Espaço", 0x20),
    ("F6", 0x75),
    ("F7", 0x76),
    ("F8", 0x77),
    ("F9", 0x78),
    ("F10", 0x79),
    ("F11", 0x7A),
    ("F12", 0x7B),
]


def active_config_paths() -> list[str]:
    paths = []
    for d in CANDIDATE_DIRS:
        if os.path.isdir(d):
            paths.append(os.path.join(d, "mangueira-ar.txt"))
    if not paths:
        os.makedirs(CANDIDATE_DIRS[0], exist_ok=True)
        paths.append(os.path.join(CANDIDATE_DIRS[0], "mangueira-ar.txt"))
    return paths


def load_config() -> dict:
    cfg = dict(DEFAULTS)
    for path in active_config_paths():
        if os.path.exists(path):
            try:
                with open(path, "r", encoding="utf-8") as f:
                    for line in f:
                        if "=" in line:
                            k, v = line.strip().split("=", 1)
                            k = k.strip()
                            v = v.strip()
                            if k in ("on", "show_hud", "flip", "key_grab", "key_blow", "key_aim", "key_edit", "key_toggle"):
                                cfg[k] = int(v)
                            elif k in cfg:
                                cfg[k] = float(v)
                            elif k not in ("listen", "edit"):
                                # Os do plugin (encostada no painel, caminhão): mantidos como estão.
                                cfg.setdefault("_outros", {})[k] = v
                break
            except Exception:
                pass
    return cfg


def save_config(cfg: dict) -> None:
    body = (
        f"on={int(cfg['on'])}\n"
        f"show_hud={int(cfg['show_hud'])}\n"
        f"base_x={cfg['base_x']:.3f}\n"
        f"base_y={cfg['base_y']:.3f}\n"
        f"base_z={cfg['base_z']:.3f}\n"
        f"gun_x={cfg['gun_x']:.3f}\n"
        f"gun_y={cfg['gun_y']:.3f}\n"
        f"gun_z={cfg['gun_z']:.3f}\n"
        f"gun_yaw={cfg['gun_yaw']:.1f}\n"
        f"gun_pitch={cfg['gun_pitch']:.1f}\n"
        f"scale={cfg['scale']:.2f}\n"
        f"flip={int(cfg['flip'])}\n"
        f"key_grab={int(cfg['key_grab'])}\n"
        f"key_blow={int(cfg['key_blow'])}\n"
        f"key_aim={int(cfg['key_aim'])}\n"
        f"key_edit={int(cfg['key_edit'])}\n"
        f"key_toggle={int(cfg['key_toggle'])}\n"
    )
    body += "".join(f"{k}={v}\n" for k, v in cfg.get("_outros", {}).items())
    for path in active_config_paths():
        try:
            with open(path, "w", encoding="utf-8") as f:
                f.write(body)
        except Exception:
            pass


class AirHoseConfigurator(QWidget):
    def __init__(self) -> None:
        super().__init__()
        self.cfg = load_config()
        self._loading = True

        self.setWindowTitle("MaxDevMod — Mangueira de Ar 3D")
        self.resize(470, 740)
        self.setStyleSheet("""
            QWidget { background: #0f172a; color: #e2e8f0; font-family: 'Segoe UI'; font-size: 13px; }
            QGroupBox {
                border: 1px solid #1e293b; border-radius: 10px; margin-top: 12px;
                padding: 12px 12px 10px 12px; background: #131c31; font-weight: 600; color: #38bdf8;
            }
            QGroupBox::title { subcontrol-origin: margin; left: 12px; padding: 0 6px; }
            QSlider::groove:horizontal { height: 6px; background: #1e293b; border-radius: 3px; }
            QSlider::handle:horizontal {
                background: #2563eb; width: 16px; height: 16px; margin: -5px 0; border-radius: 8px;
            }
            QSlider::sub-page:horizontal { background: #3b82f6; border-radius: 3px; }
            QComboBox {
                background: #1e293b; border: 1px solid #334155; border-radius: 6px;
                padding: 5px 8px; color: #f8fafc;
            }
            QPushButton {
                background: #1e293b; border: 1px solid #334155; border-radius: 8px;
                padding: 8px 14px; font-weight: 600; color: #f8fafc;
            }
            QPushButton:hover { background: #273549; }
            QCheckBox { spacing: 8px; font-weight: 600; }
        """)

        outer = QVBoxLayout(self)
        outer.setContentsMargins(14, 14, 14, 14)

        title = QLabel("Mangueira de Ar 3D — MaxDevMod")
        title.setFont(QFont("Segoe UI", 15, QFont.Weight.Bold))
        title.setStyleSheet("color: #f8fafc;")
        outer.addWidget(title)

        sub = QLabel("Alterações aplicadas AO VIVO dentro da cabine do ETS2/ATS")
        sub.setStyleSheet("color: #94a3b8; font-size: 12px; margin-bottom: 4px;")
        outer.addWidget(sub)

        scroll = QScrollArea()
        scroll.setWidgetResizable(True)
        scroll.setFrameShape(QFrame.Shape.NoFrame)
        content = QWidget()
        layout = QVBoxLayout(content)
        layout.setContentsMargins(0, 0, 6, 0)
        scroll.setWidget(content)
        outer.addWidget(scroll)

        # 1. Status & HUD
        top_box = QGroupBox("Geral")
        top_lay = QVBoxLayout(top_box)
        self.btn_power = QPushButton()
        self.btn_power.setCursor(Qt.CursorShape.PointingHandCursor)
        self.btn_power.clicked.connect(self._toggle_power)
        top_lay.addWidget(self.btn_power)

        row_chk = QHBoxLayout()
        self.chk_hud = QCheckBox("Mostrar atalhos na HUD")
        self.chk_hud.setChecked(bool(self.cfg["show_hud"]))
        self.chk_hud.stateChanged.connect(self._on_ui_change)
        row_chk.addWidget(self.chk_hud)

        self.chk_flip = QCheckBox("Inverter lado")
        self.chk_flip.setChecked(bool(self.cfg["flip"]))
        self.chk_flip.stateChanged.connect(self._on_ui_change)
        row_chk.addWidget(self.chk_flip)
        top_lay.addLayout(row_chk)
        layout.addWidget(top_box)

        # 2. Base 3D
        self.sliders = {}
        base_box = QGroupBox("Posição da BASE (fixa na cabine)")
        base_grid = QGridLayout(base_box)
        self._add_slider(base_grid, 0, "base_x", "Esquerda / Direita (X)", -1.8, 2.6, 100, "m")
        self._add_slider(base_grid, 1, "base_y", "Altura (Y)", -1.6, 1.0, 100, "m")
        self._add_slider(base_grid, 2, "base_z", "Frente / Trás (Z)", -2.2, 1.0, 100, "m")
        layout.addWidget(base_box)

        # 3. Bico / Pistola 3D (separado da base!)
        gun_box = QGroupBox("Posição e Ângulo do BICO (separado da base)")
        gun_grid = QGridLayout(gun_box)
        self._add_slider(gun_grid, 0, "gun_x", "Esquerda / Direita (X)", -1.8, 2.6, 100, "m")
        self._add_slider(gun_grid, 1, "gun_y", "Altura (Y)", -1.6, 1.0, 100, "m")
        self._add_slider(gun_grid, 2, "gun_z", "Frente / Trás (Z)", -2.2, 1.0, 100, "m")
        self._add_slider(gun_grid, 3, "gun_yaw", "Girar Bico (Yaw)", -180.0, 180.0, 1, "°")
        self._add_slider(gun_grid, 4, "gun_pitch", "Inclinar Bico (Pitch)", -80.0, 80.0, 1, "°")
        self._add_slider(gun_grid, 5, "scale", "Tamanho (Escala)", 0.45, 2.0, 100, "x")
        layout.addWidget(gun_box)

        # 4. Atalhos / Teclas
        keys_box = QGroupBox("Teclas e Botões")
        keys_grid = QGridLayout(keys_box)
        self.combos = {}
        self._add_key_combo(keys_grid, 0, "key_grab", "Pegar / Guardar mangueira:")
        self._add_key_combo(keys_grid, 1, "key_blow", "Segurar para assoprar:")
        self._add_key_combo(keys_grid, 2, "key_aim", "Travar câmera e mover só o bico:")
        self._add_key_combo(keys_grid, 3, "key_edit", "Modo posicionar no jogo:")
        self._add_key_combo(keys_grid, 4, "key_toggle", "Mostrar / Ocultar mangueira:")
        layout.addWidget(keys_box)

        # Rodapé
        foot = QHBoxLayout()
        btn_reset = QPushButton("Resetar Padrão")
        btn_reset.clicked.connect(self._reset_defaults)
        foot.addWidget(btn_reset)
        layout.addLayout(foot)

        self._loading = False
        self._refresh_power_btn()

    def _add_slider(self, grid, row, key, label, mn, mx, mult, suffix):
        lbl = QLabel(label)
        val_lbl = QLabel()
        val_lbl.setMinimumWidth(56)
        val_lbl.setAlignment(Qt.AlignmentFlag.AlignRight | Qt.AlignmentFlag.AlignVCenter)
        val_lbl.setStyleSheet("color: #38bdf8; font-weight: 600;")

        s = QSlider(Qt.Orientation.Horizontal)
        s.setMinimum(int(round(mn * mult)))
        s.setMaximum(int(round(mx * mult)))
        s.setValue(int(round(self.cfg[key] * mult)))

        def update_lbl(v):
            f = v / mult
            val_lbl.setText(f"{f:.2f}{suffix}" if mult > 1 else f"{f:.0f}{suffix}")

        update_lbl(s.value())
        s.valueChanged.connect(lambda v: (update_lbl(v), self._on_ui_change()))

        grid.addWidget(lbl, row, 0)
        grid.addWidget(s, row, 1)
        grid.addWidget(val_lbl, row, 2)
        self.sliders[key] = (s, mult)

    def _add_key_combo(self, grid, row, key, label):
        grid.addWidget(QLabel(label), row, 0)
        cb = QComboBox()
        current_vk = int(self.cfg[key])
        sel = 0
        for idx, (name, vk) in enumerate(KEY_CHOICES):
            cb.addItem(name, vk)
            if vk == current_vk:
                sel = idx
        cb.setCurrentIndex(sel)
        cb.currentIndexChanged.connect(self._on_ui_change)
        grid.addWidget(cb, row, 1)
        self.combos[key] = cb

    def _refresh_power_btn(self):
        if self.cfg["on"]:
            self.btn_power.setText("MANGUEIRA 3D: LIGADA (Clique para desligar)")
            self.btn_power.setStyleSheet(
                "background: #16a34a; border: none; border-radius: 8px; padding: 10px; font-weight: 700; color: white;"
            )
        else:
            self.btn_power.setText("MANGUEIRA 3D: DESLIGADA (Clique para ligar)")
            self.btn_power.setStyleSheet(
                "background: #dc2626; border: none; border-radius: 8px; padding: 10px; font-weight: 700; color: white;"
            )

    def _toggle_power(self):
        self.cfg["on"] = 0 if self.cfg["on"] else 1
        self._refresh_power_btn()
        save_config(self.cfg)

    def _on_ui_change(self):
        if self._loading:
            return
        self.cfg["show_hud"] = 1 if self.chk_hud.isChecked() else 0
        self.cfg["flip"] = 1 if self.chk_flip.isChecked() else 0
        for key, (s, mult) in self.sliders.items():
            self.cfg[key] = s.value() / mult
        for key, cb in self.combos.items():
            self.cfg[key] = int(cb.currentData())
        save_config(self.cfg)

    def _reset_defaults(self):
        self._loading = True
        self.cfg = dict(DEFAULTS)
        self.chk_hud.setChecked(bool(self.cfg["show_hud"]))
        self.chk_flip.setChecked(bool(self.cfg["flip"]))
        for key, (s, mult) in self.sliders.items():
            s.setValue(int(round(self.cfg[key] * mult)))
        for key, cb in self.combos.items():
            for idx in range(cb.count()):
                if int(cb.itemData(idx)) == int(self.cfg[key]):
                    cb.setCurrentIndex(idx)
                    break
        self._loading = False
        self._refresh_power_btn()
        save_config(self.cfg)


if __name__ == "__main__":
    app = QApplication(sys.argv)
    w = AirHoseConfigurator()
    w.show()
    sys.exit(app.exec())
