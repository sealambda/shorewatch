"""Custom boards as code (spec 21).

Importing the package sets the KiCad library paths before any module imports
`skidl`, which reads them at import time.
"""

from beacon_hw import env as env
