const form = Object.fromEntries(new URLSearchParams('price=100'))
const shipping = 5

console.log('you pay', form.price + shipping)
