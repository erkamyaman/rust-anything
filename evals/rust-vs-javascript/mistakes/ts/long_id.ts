interface Post {
  id: number
}

const post: Post = JSON.parse('{ "id": 9007199254740993 }')

console.log('open post', post.id)
