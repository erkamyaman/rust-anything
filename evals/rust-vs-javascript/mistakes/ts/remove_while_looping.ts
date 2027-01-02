const guests = ['Ada', 'Bob (cancelled)', 'Cem (cancelled)', 'Dilek']

for (const guest of guests) {
  if (guest.includes('cancelled')) guests.splice(guests.indexOf(guest), 1)
}

console.log('coming:', guests.join(', '))
