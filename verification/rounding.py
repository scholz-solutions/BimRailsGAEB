# /// script
# dependencies = ["duckdb==1.4.4"]
# ///
"""Regenerate the line-price reference with DuckDB fixed-point arithmetic."""

import duckdb

# GAEB 3.2 §4.6.16 and 3.3/3.4 §4.6.17, points 1, 2, 6, 7.
# DuckDB division yields DOUBLE even for DECIMAL inputs. Scale by 0.01 instead.
prices = duckdb.sql("""
    WITH base AS (
        SELECT qty, price, pct, round(qty * price, 2) AS amount
        FROM (VALUES (73.789, 9.77), (1, 0.005), (1, -0.005),
                     (0.25, 4.02), (7.5, 0.149), (250, 2345.678)) AS items(qty, price)
        CROSS JOIN (VALUES (1.5), (-2.25), (50), (0.123456)) AS rates(pct)
    ), discounted AS (
        SELECT *, round(amount * (1 - pct * 0.01), 2) AS net FROM base
    )
    SELECT qty, price, pct, amount, amount - net, net
    FROM discounted ORDER BY qty, price, pct
""")
assert all(str(t).startswith("DECIMAL") for t in prices.types)
rows = prices.fetchall()
assert any(
    tuple(map(str, row)) == ("73.789", "9.770", "1.500000", "720.92", "10.81", "710.11")
    for row in rows
)
for row in rows:
    print(*row, sep="\t")
