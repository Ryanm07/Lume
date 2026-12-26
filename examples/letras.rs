//! Quantas músicas de uma lista têm letra no tempo no LRCLIB.
fn main() {
    println!("tela cheia agora: {}", lume::mood::fullscreen());
    let list = [
        ("Skank", "Pacato Cidadão / Let 'Em In", 244.),
        ("Os Paralamas Do Sucesso", "Melô Do Marinheiro", 209.),
        ("Natiruts e Amani Kush", "Tudo Vai Dar Certo", 241.),
        ("Cidade Negra", "Pensamento (Acústico)", 193.),
        ("Skank", "Te Ver", 277.),
        ("Edu Ribeiro", "Me Namora", 278.),
        ("Charlie Brown Jr.", "Zóio De Lula", 253.),
        ("O Rappa", "Hey Joe (part. Marcelo D2)", 266.),
        ("Skank", "O Beijo E A Reza", 299.),
    ];
    for (a, t, s) in list {
        println!("{a} - {t}: {:?}", lume::lyrics::find(a, t, s).map(|l| l.map(|l| l.len())));
        std::thread::sleep(std::time::Duration::from_millis(400))
    }
}
