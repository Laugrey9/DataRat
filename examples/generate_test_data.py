#!/usr/bin/env python3
"""
Generate test CSV data for DataRat examples
Creates small.csv with 100 rows, 5 columns (id, name, age, salary, country)
"""

import csv
import random

# Sample data
NAMES = [
    "Alice", "Bob", "Carol", "Dave", "Eve", "Frank", "Grace", "Henry", "Iris", "Jack",
    "Kate", "Leo", "Mary", "Nathan", "Olivia", "Peter", "Quinn", "Rachel", "Steve", "Tina",
    "Uma", "Victor", "Wendy", "Xavier", "Yara", "Zack", "Amy", "Brian", "Chloe", "Daniel",
    "Emma", "Felix", "Gina", "Hugo", "Ivy", "James", "Karen", "Luis", "Monica", "Neil",
    "Oscar", "Paula", "Quincy", "Rosa", "Sam", "Teresa", "Ulrich", "Vera", "Walter", "Xena",
    "Yvonne", "Zachary", "Andrea", "Bruno", "Carla", "Diego", "Elena", "Fernando", "Gloria", "Hector",
    "Isabel", "Jorge", "Kristina", "Lorenzo", "Marina", "Nicolas", "Olga", "Pablo", "Ramona", "Sergio",
    "Tatiana", "Ursula", "Valentina", "Wilhelm", "Xiomara", "Yuri", "Zoey", "Alberto", "Beatriz", "Carlos",
    "Diana", "Eduardo", "Fabiana", "Gustavo", "Helena", "Ignacio", "Julia", "Klaus", "Laura", "Miguel",
    "Natalia", "Omar", "Patricia", "Roberto", "Sofia", "Tomas", "Valeria", "William", "Yasmin", "Zeus"
]

COUNTRIES = ["Spain", "USA", "France", "Germany"]

def generate_small_csv():
    """Generate small.csv with 100 rows"""
    rows = []

    for i in range(1, 101):
        row = {
            "id": i,
            "name": NAMES[i-1],
            "age": random.randint(25, 46),
            "salary": random.randint(46000, 79000),
            "country": random.choice(COUNTRIES)
        }
        rows.append(row)

    # Write to CSV
    with open('examples/small.csv', 'w', newline='', encoding='utf-8') as f:
        writer = csv.DictWriter(f, fieldnames=["id", "name", "age", "salary", "country"])
        writer.writeheader()
        writer.writerows(rows)

    print(f"[OK] Generated small.csv with {len(rows)} rows")

if __name__ == "__main__":
    generate_small_csv()
