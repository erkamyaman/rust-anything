async function isAdmin(name: string) {
  return name === 'Ada'
}

if (isAdmin('Mallory')) console.log('Mallory may delete everything')
else console.log('Mallory may not delete anything')
