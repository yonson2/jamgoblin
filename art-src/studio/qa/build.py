"""Check the saved Second Opinion rig and render the four loops and rest views."""
from pathlib import Path
import runpy

here = Path(__file__).resolve().parent
runpy.run_path(str(here.parents[2]/'tools/art/blender/check_studio.py'), init_globals={'HERE': here})
