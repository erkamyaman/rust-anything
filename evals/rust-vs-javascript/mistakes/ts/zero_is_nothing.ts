function shipping(agreed?: number) {
  return agreed || 5
}

console.log('free shipping costs', shipping(0))
