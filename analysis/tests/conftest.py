import sys
from pathlib import Path

# label.py and calibrate.py are top-level scripts in analysis/.
sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
