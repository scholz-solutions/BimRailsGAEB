# /// script
# dependencies = ["duckdb==1.4.4"]
# ///
"""Regenerate vat.tsv with DuckDB fixed-point arithmetic."""

import duckdb

# tgVATPart/TotalNetPart in GAEB DA XML 3.2–3.4. Generate the amounts from
# exact weights because DuckDB division would convert DECIMAL to DOUBLE.
rows = duckdb.sql("""
    WITH bills(id, total, pct, fixed) AS (VALUES
        (1, 20.06, NULL, 0.01),
        (2, 40.12, 2.500000, NULL),
        (3, 40.16, NULL, 0.02),
        (4, 40.16, 12.345678, NULL)
    ), sections(id, seq, rate, weight) AS (VALUES
        (1, 1, 19, 0.50), (1, 2, 7, 0.50),
        (2, 1,  7, 0.75), (2, 2,19, 0.25),
        (3, 1, 19, 0.25), (3, 2, 0, 0.25), (3, 3, 7, 0.50),
        (4, 1,  7, 0.25), (4, 2, 7, 0.25), (4, 3,19, 0.50)
    ), adjusted AS (
        SELECT *, coalesce(total - fixed, round(total * (1 - pct * 0.01), 2)) AS net
        FROM bills
    ), parts AS (
        SELECT id, rate, sum(weight)::DECIMAL(3,2) AS fraction
        FROM sections GROUP BY id, rate
    ), shares AS (
        SELECT *, round((total - net) * fraction, 2) AS share,
            row_number() OVER (PARTITION BY id ORDER BY fraction DESC, rate DESC) AS priority
        FROM parts JOIN adjusted USING (id)
    ), bases AS (
        SELECT *, total * fraction - share -
            CASE WHEN priority = 1 THEN total - net - sum(share) OVER (PARTITION BY id)
            ELSE 0 END AS taxable
        FROM shares
    ), taxes AS (
        SELECT id, sum(round(taxable * rate * 0.01, 2)) AS tax
        FROM bases GROUP BY id HAVING sum(fraction) = 1 AND sum(taxable) = max(net)
    )
    SELECT id, total, pct, fixed, net, net + tax AS gross, rate, total * weight AS amount
    FROM adjusted JOIN taxes USING (id) JOIN sections USING (id)
    ORDER BY id, seq
""")
assert all(str(rows.types[i]).startswith("DECIMAL") for i in (1, 2, 3, 4, 5, 7))
data = rows.fetchall()
assert len(data) == 10 and str(data[0][5]) == "22.66"
for key, total, pct, fixed, net, gross, rate, amount in data:
    field = "DiscountAmt" if pct is None else "DiscountPcnt"
    assert amount == amount.quantize(total)
    print(
        key,
        total,
        field,
        fixed if pct is None else pct,
        net,
        gross,
        rate,
        f"{amount:.2f}",
        sep="\t",
    )
