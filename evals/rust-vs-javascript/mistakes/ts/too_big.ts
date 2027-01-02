function bytes(width: number, height: number) {
  return width * height * 4
}

console.log('the picture needs', bytes(30000, 30000), 'bytes')
