//! A held-out comparison using only invented geometry and labels.
mod scoring;

fn main() {
    println!("Invented labels · touch versus frozen reach · no field accuracy claim");
    println!("{}", scoring::example().score().expect("valid invented study"));
}
