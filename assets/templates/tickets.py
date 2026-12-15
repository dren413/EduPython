# A cinema gives a group discount for five tickets or more.
tickets = int(input("How many cinema tickets? "))

if tickets >= 5:
    price = 7
else:
    price = 9

total = tickets * price
print("Total:", total, "EUR")
