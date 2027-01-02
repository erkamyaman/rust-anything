interface Order {
  id: number
  paid: boolean
}

const order: Order = JSON.parse('{ "id": 7, "paid": "false" }')

console.log(order.paid ? 'ship it' : 'wait for the money')
