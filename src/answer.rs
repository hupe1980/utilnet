//! Answers: what a reviewer says about the questions, kept so that they can be saved and replayed.

use crate::{Error, Network};

impl Network {
    /// Accepts a question as it is: a loose end that is the real end of a cable, sources meant to run meshed, a length
    /// that is right. [`check`](Network::check) no longer lists it.
    ///
    /// The acceptance stays until [`reopen`](Network::reopen), whatever later changes do; save
    /// [`accepted`](Network::accepted) and replay it after the next import. An id the current check does not ask
    /// (accepted ones included) is refused: replaying an answer to a question that no longer arises tells you so.
    ///
    /// ```
    /// use utilnet::{Coord, Element, Network, Reach, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(40.0, 0.0)]))?;
    /// net.connect(&Reach::new());
    /// assert_eq!(net.check()[0].id, "loose-end:C1:end");
    ///
    /// net.accept("loose-end:C1:end")?;
    /// assert!(net.check().is_empty());
    /// assert_eq!(net.accepted(), ["loose-end:C1:end"]);
    /// assert!(net.accept("loose-end:C9:end").is_err());
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn accept(&mut self, question: &str) -> Result<(), Error> {
        if !self.asked().ids.contains_key(question) {
            return Err(Error::UnknownQuestion(question.to_string()));
        }
        self.accepted.insert(question.to_string());
        Ok(())
    }

    /// Withdraws an acceptance; [`check`](Network::check) lists the question again if the data still raise it.
    /// Returns whether it was accepted.
    pub fn reopen(&mut self, question: &str) -> bool {
        self.accepted.remove(question)
    }

    /// The accepted question ids, sorted: what to save, and to replay with [`accept`](Network::accept).
    pub fn accepted(&self) -> Vec<&str> {
        self.accepted.iter().map(String::as_str).collect()
    }

    /// Records that two elements are not joined: the connection between them goes, recorded or inferred, and
    /// [`connect`](Network::connect) never infers it again.
    ///
    /// The answer narrows the choice: run `connect` again, and a line end with one candidate left joins that one, with
    /// its evidence; with none left it is a loose end. [`link`](Network::link) of the pair lifts the separation: the
    /// later answer wins. Refused for unknown ids, an element with itself, and containers, as `link` is.
    ///
    /// ```
    /// use utilnet::{Basis, Coord, Element, Evidence, Network, Reach, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(50.0, 0.0)]))?;
    /// net.add(Element::point("K1", Role::Device, "cabinet", Coord::new(50.75, 1.0)))?;
    /// net.add(Element::point("K2", Role::Device, "cabinet", Coord::new(50.75, -1.0)))?;
    /// let reach = Reach::new().object("cabinet", 2.0);
    /// net.connect(&reach);
    /// let asked = |net: &Network, id: &str| net.check().iter().any(|q| q.id == id);
    /// assert!(asked(&net, "several-candidates:C1:end"));
    ///
    /// net.separate("C1", "K2")?;
    /// net.connect(&reach);
    /// assert!(!asked(&net, "several-candidates:C1:end"));
    /// assert_eq!(net.neighbours("C1")?[0], ("K1", &Basis::Inferred(Evidence::NearObject { metres: 1.25 })));
    /// assert_eq!(net.separations(), [("C1", "K2")]);
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn separate(&mut self, a: &str, b: &str) -> Result<(), Error> {
        let (i, j) = self.pair(a, b)?;
        self.changed();
        self.apart.insert((i.min(j), i.max(j)));
        self.unjoin(i, j);
        Ok(())
    }

    /// The pairs answered as not joined, each with the smaller id first, sorted: what to save, and to replay with
    /// [`separate`](Network::separate).
    pub fn separations(&self) -> Vec<(&str, &str)> {
        let mut out: Vec<(&str, &str)> = self
            .apart
            .iter()
            .map(|&(i, j)| {
                let (a, b) = (self.elements[i].id.as_str(), self.elements[j].id.as_str());
                if a <= b { (a, b) } else { (b, a) }
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// Sets an element open or closed, such as the normally open switch between two stations. Connections stay as
    /// they are; parts, traces, questions and feeders follow at once.
    ///
    /// ```
    /// use utilnet::{Coord, Element, Network, Reach, Role};
    ///
    /// let mut net = Network::new();
    /// net.add(Element::point("S1", Role::Source, "station", Coord::new(0.0, 0.0)))?;
    /// net.add(Element::line("C1", "cable", vec![Coord::new(0.0, 0.0), Coord::new(50.0, 0.0)]))?;
    /// net.add(Element::point("SW", Role::Device, "switch", Coord::new(50.0, 0.0)))?;
    /// net.add(Element::line("C2", "cable", vec![Coord::new(50.0, 0.0), Coord::new(100.0, 0.0)]))?;
    /// net.add(Element::point("S2", Role::Source, "station", Coord::new(100.0, 0.0)))?;
    /// net.connect(&Reach::new());
    /// assert_eq!(net.check()[0].id, "several-sources:S1");
    ///
    /// net.set_open("SW", true)?;
    /// assert!(net.check().is_empty());
    /// assert_eq!(net.feeders().len(), 2);
    /// # Ok::<(), utilnet::Error>(())
    /// ```
    pub fn set_open(&mut self, id: &str, open: bool) -> Result<(), Error> {
        let i = self.index_of(id)?;
        self.changed();
        self.elements[i].open = open;
        Ok(())
    }
}
