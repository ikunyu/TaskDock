"""Regenerate src/data/food-options.ts from the 吃什么 workbook.

Usage: python scripts/import-food.py ["C:\\path\\to\\吃什么.xlsx"]
Sheet columns: 店名 / 位置 / 价格 (低/中/高). Row order is preserved.
"""
import json
import sys
from pathlib import Path

import openpyxl

root = Path(__file__).resolve().parents[1]
source = Path(sys.argv[1]) if len(sys.argv) > 1 else Path.home() / "Desktop" / "吃什么.xlsx"
if not source.exists():
    sys.exit(f"workbook not found: {source}")

wb = openpyxl.load_workbook(source, data_only=True)
ws = wb[wb.sheetnames[0]]
rows = [list(row) for row in ws.iter_rows(values_only=True)]
header = [str(cell).strip() if cell is not None else "" for cell in rows[0]]
try:
    name_col, place_col, price_col = (
        header.index("店名"),
        header.index("位置"),
        header.index("价格"),
    )
except ValueError:
    sys.exit(f"expected 店名/位置/价格 columns, got {header}")

options = []
for row in rows[1:]:
    name = row[name_col]
    if not name:
        continue
    place = row[place_col] or "未知"
    price = row[price_col] or "低"
    options.append((str(name).strip(), str(place).strip(), str(price).strip()))

lines = [
    "export interface FoodOption {",
    "  name: string;",
    "  place: string;",
    "  price: FoodPrice;",
    "}",
    "export type FoodPrice = '低' | '中' | '高';",
    "",
    "// Source: 吃什么.xlsx (店名 / 位置 / 价格). Regenerate with scripts/import-food.py.",
    "export const FOOD_OPTIONS: FoodOption[] = [",
]
for name, place, price in options:
    lines.append(
        f"  {{ name: {json.dumps(name, ensure_ascii=False)}, "
        f"place: {json.dumps(place, ensure_ascii=False)}, "
        f"price: {json.dumps(price, ensure_ascii=False)} as FoodPrice }},"
    )
lines += [
    "];",
    "",
    "export const FOOD_PLACES: string[] = [...new Set(FOOD_OPTIONS.map((item) => item.place))];",
    "export const FOOD_PRICES: FoodPrice[] = ['低', '中', '高'];",
    "",
]
out = root / "src" / "data" / "food-options.ts"
out.write_text("\n".join(lines), encoding="utf-8")
print(f"{out.relative_to(root)}: {len(options)} rows from {source.name}")
