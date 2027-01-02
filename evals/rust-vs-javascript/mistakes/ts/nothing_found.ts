const guests = [
  { name: 'Ada', table: 4 },
  { name: 'Grace', table: 7 },
]
const linus = guests.find((guest) => guest.name === 'Linus')

console.log('Linus sits at table', linus.table)
