# SPDX-License-Identifier: GPL-3.0-or-later
"""Task C5l: the test-car root, ignored/testcars/root, for csp_oracle runs on cars no install has.

re/csp/fakeac/content links to the real install, so test cars live in a second fake root: its
files and folders are links to re/csp/fakeac's (or to what fakeac links to), except content/,
a real folder whose subfolders link to the install's, except cars/, which holds the test cars
and a link to bmw_m3_e30 (csp_oracle's race.ini car). Each test car is ks_ferrari_488_gt3's
data.acd unpacked (tools/acd_extract.py) with its tyres.ini / car.ini edited, plus a copy of its
collider. Nothing is ever written into the game install: it is only read, and links point at it.

Usage: python tools/csp_oracle/testcars.py [car...]   (from the repo root; rebuilds content/cars/, or only those cars)
Then: csp_oracle.exe ignored/testcars/root <run> <cfg> --car tc_thermal
      --car-data ignored/testcars/root/content/cars/tc_thermal/data ...
"""
import os, shutil, subprocess, sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FAKE = REPO / "re/csp/fakeac"
ROOT = REPO / "ignored/testcars/root"
BASE = "ks_ferrari_488_gt3"

GRIP = "\t20\t60\t90\t120\n0\t0.85\t0.98\t1.0\t0.9\n0.5\t0.8\t0.97\t1.0\t0.88\n1\t0.75\t0.95\t0.99\t0.85\n"
INLINE = "(20,0=0.9|80,0=1|110,0=0.92|20,1=0.95|80,1=1|110,1=0.9)"
# a 2D table whose first key's y is negative, over a wheel's load in N
SIGNED = "(1000,-0.5=0.9|5000,-0.5=1|1000,0.5=0.95|5000,0.5=1.02)"


def junction(link, target):
    subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)], check=True, capture_output=True)


def root():
    """Links for everything fakeac has, once; content/ a real folder of links but cars/."""
    ROOT.mkdir(parents=True, exist_ok=True)
    for e in FAKE.iterdir():
        link = ROOT / e.name
        if e.name == "content" or e.suffix == ".txt" or os.path.lexists(link):
            continue
        target = Path(os.path.realpath(e))
        if e.name == "cache":
            # CSP writes its AI-line caches here: its own copy, so runs on fakeac can't race these
            shutil.copytree(target, link)
        elif target.is_dir():
            junction(link, target)
        else:
            os.link(target, link)  # fakeac's own files (acs.exe, dwrite.dll ...), never the install's
    content = Path(os.path.realpath(FAKE / "content"))
    (ROOT / "content").mkdir(exist_ok=True)
    for e in content.iterdir():
        link = ROOT / "content" / e.name
        if e.is_dir() and e.name != "cars" and not os.path.lexists(link):
            junction(link, e)
    return content / "cars" / BASE


class Ini:
    """Line edits that keep the rest of the file as it is."""

    def __init__(self, text):
        self.lines = text.replace("\r\n", "\n").split("\n")

    def section(self, name):
        head = f"[{name}]"
        start = next(i for i, l in enumerate(self.lines) if l.strip() == head)
        end = next((i for i in range(start + 1, len(self.lines)) if self.lines[i].strip().startswith("[")), len(self.lines))
        return start, end

    def set(self, sec, key, value):
        if not any(l.strip() == f"[{sec}]" for l in self.lines):
            self.lines += ["", f"[{sec}]"]
        start, end = self.section(sec)
        for i in range(start + 1, end):
            if self.lines[i].split("=")[0].strip() == key:
                self.lines[i] = f"{key}={value}"
                return
        self.lines.insert(start + 1, f"{key}={value}")

    def drop(self, sec, key):
        start, end = self.section(sec)
        self.lines[start + 1:end] = [l for l in self.lines[start + 1:end] if l.split("=")[0].strip() != key]

    def copy(self, sec, new, changes=()):
        start, end = self.section(sec)
        self.lines += ["", f"[{new}]"] + self.lines[start + 1:end]
        for k, v in changes:
            self.set(new, k, v)

    def text(self):
        return "\r\n".join(self.lines)


def thermal(t, c):
    """THERMAL_MODEL objects: a file map, an inline map, a missing map file (curve), no curve; the _MAP
    holders inline, from a file and missing; an inline and a missing 1D lookup table."""
    t.set("THERMAL_MODEL", "VERSION", "5")
    t.set("THERMAL_MODEL", "EXTRA_LAYERS", "10")
    t.set("THERMAL_FRONT", "PERFORMANCE_MAP", "tc_grip.2Dlut")
    t.set("THERMAL_FRONT", "OPTIMAL_TEMP_OFFSET", "4")
    t.set("THERMAL_REAR", "PERFORMANCE_MAP", INLINE)
    t.set("THERMAL_FRONT_1", "PERFORMANCE_MAP", "tc_missing.2Dlut")
    t.drop("THERMAL_REAR_1", "PERFORMANCE_CURVE")
    t.set("FRONT", "PRESSURE_GAIN_MAP", INLINE)
    t.set("FRONT", "SLIP_CURVE_X_MAP", "tc_grip.2Dlut")
    t.set("FRONT", "SLIP_CURVE_Y_MAP", "tc_missing.2Dlut")
    t.set("FRONT", "CAMBER_SPRING_MULT_MAP", INLINE)
    t.set("FRONT", "CAMBER_SPRING_MULT", "(0=1|5=1.05|10=1.1)")
    t.set("REAR", "CAMBER_PRESSURE_LOAD_GAIN_LAT_MAP", "tc_grip.2Dlut")
    t.set("REAR", "CAMBER_PRESSURE_LOAD_STRETCH_LAT_MAP", INLINE)
    t.set("REAR", "CAMBER_SPRING_MULT", "tc_missing.lut")


def master(t, c):
    """USE_MASTER_CURVE (fitted curve, gain path, a map read but unused) with DEBUG; PERFORMANCE_MAP
    holders without values (an empty file, an empty inline table) and a CAMBER_SPRING_MULT_MAP one."""
    t.set("THERMAL_MODEL", "VERSION", "5")
    t.set("THERMAL_MODEL", "DEBUG", "1")
    t.set("THERMAL_FRONT", "USE_MASTER_CURVE", "1")
    t.set("THERMAL_FRONT", "PERFORMANCE_MAP", INLINE)
    t.set("THERMAL_FRONT", "OPTIMAL_TEMP_OFFSET", "4")
    t.set("THERMAL_REAR", "USE_MASTER_CURVE", "1")
    t.set("THERMAL_REAR", "USE_PRACTICAL_TEMP", "0")
    t.set("THERMAL_REAR", "MASTER_CURVE_GAIN", "1.2")
    t.set("THERMAL_REAR", "MASTER_CURVE_K_A", "3.5, 1.2")
    t.set("THERMAL_REAR", "GLASS_TRANSITION", "-20")
    (c / "data/tc_empty.2Dlut").write_text("")
    t.set("THERMAL_FRONT_1", "PERFORMANCE_MAP", "tc_empty.2Dlut")
    t.set("THERMAL_REAR_1", "PERFORMANCE_MAP", "()")
    t.set("REAR", "CAMBER_SPRING_MULT_MAP", "()")


def old(t, c):
    """tyres [HEADER] VERSION 3 and THERMAL_MODEL VERSION 3 (THERMAL2_* sections)."""
    t.set("HEADER", "VERSION", "3")
    t.set("THERMAL_MODEL", "VERSION", "3")
    for s in ["FRONT", "REAR", "FRONT_1", "REAR_1"]:
        t.copy(f"THERMAL_{s}", f"THERMAL2_{s}", [("SURFACE_TO_AMBIENT", "6")])


def no_fk(t, c):
    """FRICTION_K / ROLLING_K missing from every thermal section."""
    for s in ["FRONT", "REAR", "FRONT_1", "REAR_1"]:
        t.drop(f"THERMAL_{s}", "FRICTION_K")
        t.drop(f"THERMAL_{s}", "ROLLING_K")


def own_rain(t, c):
    """A car on CSP's drm_* list with its own rain compound: it gets generated rain tyres anyway."""
    for s in ["FRONT", "REAR"]:
        t.copy(f"{s}_1", f"{s}_2", [("NAME", "Wet"), ("SHORT_NAME", "W"), ("TYPE_HINT", "RAIN")])
        t.copy(f"THERMAL_{s}_1", f"THERMAL_{s}_2")


def inertia(t, c, value="1900,2150,470"):
    """car.ini (Task K2): no [BASIC] INERTIA, an [EXPLICIT_INERTIA] section instead; VERSION stays 1
    (a plain car, so a Vanilla run can drive it too)."""
    f = c / "data/car.ini"
    i = Ini(f.read_text(encoding="latin-1"))
    i.drop("BASIC", "INERTIA")
    i.set("EXPLICIT_INERTIA", "INERTIA", value)
    f.write_text(i.text(), encoding="latin-1", newline="")


def tester(t, c):
    """C5l Resume 25: PRESSURE_GAIN_MAP on the default compound (INDEX=1: G7's volume curve, +0x14a6100), a
    2D table front and a file rear; and a tyre_tester.ini, so the extension's +0x308 tyre tester exists
    (offline races only); its on-flag (+8) no ini sets, csp_oracle forces it (CSP_ORACLE_FINISH=1)."""
    t.set("FRONT_1", "PRESSURE_GAIN_MAP", INLINE)
    t.set("REAR_1", "PRESSURE_GAIN_MAP", "tc_grip.2Dlut")
    (c / "data/tyre_tester.ini").write_text("")
    # C5l Resume 30: SCTM::solve's 2D maps (cfg+0x208 / +0x218 + 8·axle), load by combined slip; the rear X
    # map's first key has y < 0, so the body signs the slip by side (+0x68fd60, +0x68f640)
    t.set("FRONT_1", "SLIP_CURVE_X_MAP", INLINE)
    t.set("REAR_1", "SLIP_CURVE_X_MAP", SIGNED)
    t.set("FRONT_1", "SLIP_CURVE_Y_MAP", "tc_grip.2Dlut")
    t.set("REAR_1", "SLIP_CURVE_Y_MAP", SIGNED)


def cosmic(t, c):
    """C5l Resume 25: VRC alpha 2026 (COSMIC both axles) with suspensions.ini [COSMIC] ENABLE_WHEEL_BODIES=1,
    the cosmic suspension's +0x78 flag G7 tests (+0x8752b2)."""
    f = c / "data/suspensions.ini"
    i = Ini(f.read_text(encoding="latin-1"))
    i.set("COSMIC", "ENABLE_WHEEL_BODIES", "1")
    f.write_text(i.text(), encoding="latin-1", newline="")
    # C5l Resume 30: SCTM's camber 2D maps (+0x68f820, cfg+0x268 / +0x278) on the default compound (INDEX=2);
    # they need the model's camber curve, which VRC has and the 488-based cars do not
    t.set("FRONT_2", "CAMBER_PRESSURE_LOAD_GAIN_LAT_MAP", INLINE)
    t.set("REAR_2", "CAMBER_PRESSURE_LOAD_STRETCH_LAT_MAP", "tc_grip.2Dlut")


# tc_all's tyre extension keys, every one off its default (csp::tyre_ext)
EXTENSION = {"USE_NEW_ROLL_RADIUS": 1, "USE_NEW_RR_SLIP": 1, "SLIP_VERSION": 1, "USE_NEW_RELAX_LENGTH": 1, "USE_RELAX_LENGTH_ON_FORCE": 1,
             "USE_NEW_VKM": 1, "ENABLE_COMPONENT_SLIP_VEL": 1, "USE_CP_FLEX": 1, "SIDEWALL_STRETCH_SCALE": 0.5, "LATERAL_RAYS": 5,
             "LONGITUDINAL_RAYS": 8, "MAX_RAY_ANGLE": 45, "MAX_RAY_WIDTH_RATIO": 1.1, "DISABLE_RAY_DOUBLING": 1, "ENABLE_RAY_FORCE_WEIGHTING": 1,
             "FREQUENCY_SENSITIVITY": 0.1, "FREQUENCY_REF": 20, "PRACTICAL_TEMP_RATIO": 0.4, "CS_WEAR_MULT": 1.2, "CS_TEMP_MULT": 1.1,
             "CS_GRIP_MULT": 0.8, "GENERATE_EXTRA_TYRES": 1}
# tc_all's compound keys (csp::tyre_compound), near their defaults but not on them, in every compound
COMPOUND = {"SAT_PEAK_K": 0.75, "SAT_MULT": 0.25, "SAT_MIN_REF": -0.02, "SAT_LOAD_K": -0.00001, "SAT_MULT_K": 0.85, "SAT_SPEED": 2.5,
            "SAT_CAMBER_GAIN": 0.05, "COMBINED_FACTOR_1": 0.1, "COMBINED_FACTOR_LOAD_K": 0.00001, "COMBINED_FACTOR_BRAKE_MULT": 1.1,
            "DROPOFF_FACTOR_0": 50, "DROPOFF_FACTOR_1": 1.1, "FALLOFF_YSPEED_MULT": 0.9, "FALLOFF_LOAD_K1": 0.00001, "FALLOFF_LOAD_K2": 0.00001,
            "HYST_ALPHA": 0.9, "HYST_BETA": 1500, "HYST_SHAPE": 1.1, "HYST_TIME_CONST": 2.5, "HYST_RATIO": 0.1, "HYST_MAX_VEL": 8,
            "SIDEWALL_K_MULT": 1.2, "SIDEWALL_K_MULT_X": 1.2, "SIDEWALL_K_EXP": 2.2, "SIDEWALL_MAX_DEFLECTION": 0.12, "SIDEWALL_TREAD_MASS": 4.5,
            "RELAXATION_LENGTH_SLIP_EXP": 1.8, "RELAXATION_LENGTH_MULT_X": 1.1, "RELAXATION_LENGTH_VERT": 0.02, "SLIP_VEL_MULT": 1.05,
            "SLIP_VEL_MULT_SCALE": 1.1, "SLIP_VEL_OFFSET": 0.1, "SLIP_FREQUENCY_SCALE": 1.1, "SLIP_CS_FACTOR_0": 0.05, "DX_CAMBER_REF": 2.5,
            "DX_CAMBER_MULT": 1.05, "PRESSURE_GROWTH_GAIN": 0.01, "PRESSURE_IDEAL_X_MULT": 1.02, "GRIP_MULT_X": 1.02, "GRIP_MULT_Y": 0.98,
            "LOAD_SENS_MULT_X": 1.05, "LOAD_SENS_MULT_Y": 0.95, "ROLLING_RADIUS_MULT": 0.01, "RADIUS_ANGULAR_K_2": 0.01, "SPRING_ANGULAR_K": 0.01,
            "WEAR_RATE": 1.1, "WEAR_MU_K": 0.01, "OVERRIDE_BLANKETS_TEMP": 70, "DAMP_MIN": 100, "DAMP_MAX_VEL": 5000, "TYPE_HINT": "SLICK"}
# tc_all's car script: one call of each ported native a step (docs/csp/coverage.md), the rpm limit made of all their results
SCRIPT = """-- Task C7: tc_all's car script, written for the test car (never a mod's)
local data = ac.accessCarPhysics()
local item = ac.getScriptSetupValue('tc_all_limit')
local lut = ac.DataLUT11.parse('|0=0.98|10000=1|20000=1.02|')
local grip = ac.DataLUT21.carData(0, 'tc_grip.2Dlut')
local button = ac.ControlButton('__EXT_CAR_TC_ALL')
-- car.ini: INIConfig.carData of tyres.ini (CSP's generated tyres) is not ported
local radius = ac.INIConfig.carData(0, 'car.ini'):get('BASIC', 'TOTALMASS', 600) / 1000
local packed = ac.StructItem.combine({ x = ac.StructItem.float() })
function script.update(dt)
  local sim, car = ac.getSim(), ac.getCar(0)
  if sim.isInMainMenu or car.isAIControlled then return end
  packed.x = data.rpm
  local k = lut:get(data.rpm) * grip:get(vec2(data.wheels[0].load / 1000, 0.5)) * (button:down() and 0.5 or 1)
  k = k * (#ac.structBytes(packed) + #ac.encodeBase64('tc_all') + ac.getPatchVersionCode() % 7) / 16
  ac.setEngineRPMLimit(item.value * k + radius, false)
  ac.overrideCarState('fuel', car.rpmLimiter / 1000)
end
"""


def everything(t, c):
    """Task C7: every ported feature that can live in one car (docs/csp/coverage.md), on ks_ferrari_f2004
    (compounds 0 soft, 1 medium = [COMPOUND_DEFAULT] the drive's, 2 hard): the tyre extension keys, thermal
    VERSION 5 with its layers and DEBUG, a PERFORMANCE_MAP file and master curves on the drive's compound,
    every _MAP holder there (PRESSURE_GAIN_MAP = the volume curve), empty and missing holders on the hard
    one, CSP's compound keys, tyre_tester.ini, RIM_RATE, [EXPLICIT_INERTIA] and a car script."""
    for k, v in EXTENSION.items():
        t.set("_EXTENSION", k, v)
    t.set("THERMAL_MODEL", "VERSION", "5")
    t.set("THERMAL_MODEL", "EXTRA_LAYERS", "10")
    t.set("THERMAL_MODEL", "DEBUG", "1")
    t.set("THERMAL_FRONT", "PERFORMANCE_MAP", INLINE)
    t.set("THERMAL_REAR", "USE_MASTER_CURVE", "1")
    t.set("THERMAL_FRONT_1", "PERFORMANCE_MAP", "tc_grip.2Dlut")
    t.set("THERMAL_FRONT_1", "OPTIMAL_TEMP_OFFSET", "4")
    for k, v in [("USE_MASTER_CURVE", "1"), ("USE_PRACTICAL_TEMP", "0"), ("MASTER_CURVE_GAIN", "1.2"), ("MASTER_CURVE_K_A", "3.5, 1.2"), ("GLASS_TRANSITION", "-20")]:
        t.set("THERMAL_REAR_1", k, v)
    (c / "data/tc_empty.2Dlut").write_text("")
    t.set("THERMAL_FRONT_2", "PERFORMANCE_MAP", "tc_empty.2Dlut")
    t.set("THERMAL_REAR_2", "PERFORMANCE_MAP", "tc_missing.2Dlut")
    for s in ["FRONT", "REAR", "FRONT_1", "REAR_1", "FRONT_2", "REAR_2"]:
        for k, v in COMPOUND.items():
            t.set(s, k, v)
    t.set("FRONT_1", "PRESSURE_GAIN_MAP", INLINE)
    t.set("REAR_1", "PRESSURE_GAIN_MAP", "tc_grip.2Dlut")
    t.set("FRONT_1", "SLIP_CURVE_X_MAP", "tc_grip.2Dlut")
    t.set("FRONT_1", "SLIP_CURVE_Y_MAP", INLINE)
    t.set("FRONT_1", "CAMBER_SPRING_MULT_MAP", INLINE)
    t.set("FRONT_1", "CAMBER_SPRING_MULT", "(0=1|5=1.05|10=1.1)")
    t.set("REAR_1", "CAMBER_PRESSURE_LOAD_GAIN_LAT_MAP", "tc_grip.2Dlut")
    t.set("REAR_1", "CAMBER_PRESSURE_LOAD_STRETCH_LAT_MAP", INLINE)
    t.set("FRONT_2", "CAMBER_SPRING_MULT_MAP", "()")
    t.set("REAR_2", "SLIP_CURVE_Y_MAP", "tc_missing.2Dlut")
    (c / "data/tyre_tester.ini").write_text("")
    f = c / "data/suspensions.ini"
    s = Ini(f.read_text(encoding="latin-1"))
    s.set("FRONT", "RIM_RATE", "450000")
    s.set("REAR", "RIM_RATE", "500000")
    f.write_text(s.text(), encoding="latin-1", newline="")
    inertia(t, c, "750,800,120")  # an F1 car of ~600 kg
    (c / "data/script.lua").write_text(SCRIPT)
    f = c / "data/setup.ini"
    s = Ini(f.read_text(encoding="latin-1"))
    for k, v in [("ID", "tc_all_limit"), ("DEFAULT", "18000"), ("MIN", "15000"), ("MAX", "20000"), ("STEP", "100"), ("NAME", "tc_all limit")]:
        s.set("CUSTOM_SCRIPT_ITEM_0", k, v)
    f.write_text(s.text(), encoding="latin-1", newline="")


CARS = {"tc_thermal": thermal, "tc_master": master, "tc_v3": old, "tc_nofk": no_fk, "drm_aero": own_rain, "tc_inertia": inertia, "tc_tester": tester, "tc_cosmic": cosmic, "tc_all": everything}
PLAIN = {"tc_inertia"}
# cars not made from BASE
BASES = {"tc_cosmic": "vrc_formula_alpha_2026_csp", "tc_all": "ks_ferrari_f2004"}


def main():
    base = root()
    cars = ROOT / "content/cars"
    # (ignored/ itself may be a link: a worktree's points at the main folder's)
    if cars.is_symlink() or cars.is_junction():
        sys.exit(f"{cars} is not the test root's own folder")
    cars.mkdir(exist_ok=True)
    # names given: only those cars are rebuilt, the others stay (a run may be using them)
    names = sys.argv[1:] or list(CARS)
    for e in cars.iterdir():
        if e.is_junction():
            if not sys.argv[1:]:
                os.rmdir(e)  # the link only, never what it points at
        elif e.name in names:
            shutil.rmtree(e)
    # CSP refuses to start a race whose race.ini car is missing (csp_oracle: MODEL=bmw_m3_e30)
    if not os.path.lexists(cars / "bmw_m3_e30"):
        junction(cars / "bmw_m3_e30", base.parent / "bmw_m3_e30")
    for name in names:
        edit, car = CARS[name], cars / name
        src = base.parent / BASES.get(name, BASE)
        subprocess.run([sys.executable, "-I", str(REPO / "tools/acd_extract.py"), "--car", str(src), "--out", str(car / "data")], check=True, capture_output=True)
        for f in ["collider.kn5", "driver_base_pos.knh"]:
            shutil.copy(src / f, car / f)
        data = car / "data"
        (data / "tc_grip.2Dlut").write_text(GRIP)
        t = Ini((data / "tyres.ini").read_text(encoding="latin-1"))
        edit(t, car)
        (data / "tyres.ini").write_text(t.text(), encoding="latin-1", newline="")
        c = Ini((data / "car.ini").read_text(encoding="latin-1"))
        if name not in PLAIN:
            c.set("HEADER", "VERSION", "extended-2")
        (data / "car.ini").write_text(c.text(), encoding="latin-1", newline="")
        print(f"{name}: {car}")


if __name__ == "__main__":
    main()
