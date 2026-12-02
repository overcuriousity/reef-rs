"""Writes reference values for the carbonate-system tests, computed with PyCO2SYS.

Run once from the repository root; the CSV is committed and the tests never run Python.
Options: total pH scale, carbonic acid constants of Lueker et al. 2000, bisulfate of
Dickson 1990, total boron of Uppstrom 1974.
"""
import csv
import itertools

import PyCO2SYS as pyco2

rows = [["temp_c", "sal", "ta_umol_kg", "dic_umol_kg", "ph_total", "pco2_uatm", "omega_arag"]]
for t, s, ta, dic in itertools.product([20, 25, 28], [33, 35], [1800, 2300, 2800], [1600, 2000, 2400]):
    if dic >= ta:
        continue
    r = pyco2.sys(
        par1=ta, par2=dic, par1_type=1, par2_type=2, salinity=s, temperature=t,
        opt_pH_scale=1, opt_k_carbonic=10, opt_k_bisulfate=1, opt_total_borate=1,
    )
    rows.append([t, s, ta, dic, r["pH_total"], r["pCO2"], r["saturation_aragonite"]])

with open("crates/reef-core/tests/data/carbonate_vectors.csv", "w", newline="") as f:
    csv.writer(f).writerows(rows)
print(len(rows) - 1, "rows written")
