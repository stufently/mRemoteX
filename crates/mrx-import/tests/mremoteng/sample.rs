//! Makes a `confCons.xml`.

/// An entry with the attributes that count here.
#[derive(Clone)]
pub struct Item {
    attributes: Vec<(String, String)>,
    children: Vec<Item>,
}

impl Item {
    /// Replaces the attribute if it is there.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self = self.without(name);
        self.attributes.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn without(mut self, name: &str) -> Self {
        self.attributes.retain(|(other, _)| other != name);
        self
    }

    /// Takes all from its folder. As in the file, the password is not there then.
    pub fn heir(self) -> Self {
        self.with("InheritPort", "true")
            .with("InheritUsername", "true")
            .with("InheritPassword", "true")
            .with("InheritOpeningCommand", "true")
            .with("Password", "")
    }

    fn write(&self, xml: &mut String) {
        xml.push_str("<Node");
        for (name, value) in &self.attributes {
            xml.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
        xml.push_str(">\n");
        for child in &self.children {
            child.write(xml);
        }
        xml.push_str("</Node>\n");
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
        .replace('\n', "&#xA;")
        .replace('\t', "&#x9;")
}

/// Port 22, without a user and a password.
pub fn ssh(name: &str) -> Item {
    let item = Item {
        attributes: Vec::new(),
        children: Vec::new(),
    };
    item.with("Name", name)
        .with("Type", "Connection")
        .with("Descr", "")
        .with("Id", &format!("id-{name}"))
        .with("Protocol", "SSH2")
        .with("Hostname", &format!("{name}.example"))
        .with("Port", "22")
        .with("Username", "")
        .with("Password", "")
}

/// As mRemoteNG makes a new one: with the port of RDP.
pub fn folder(name: &str, children: Vec<Item>) -> Item {
    let mut item = ssh(name)
        .with("Type", "Container")
        .with("Protocol", "RDP")
        .with("Hostname", "")
        .with("Port", "3389");
    item.children = children;
    item
}

/// A folder with admin on port 2222 and a password.
pub fn prod(children: Vec<Item>) -> Item {
    folder("Prod", children)
        .with("Username", "admin")
        .with("Port", "2222")
        .with("Password", "UHJvZA==")
}

pub fn xml_with(version: &str, root: &str, content: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
        <mrng:Connections xmlns:mrng=\"http://mremoteng.org\" Name=\"Connections\" \
        Export=\"false\" ConfVersion=\"{version}\" {root}>\n\
        {content}</mrng:Connections>"
    )
}

/// Looks encrypted, and no password opens it.
pub const PLAIN: &str = "EncryptionEngine=\"AES\" BlockCipherMode=\"GCM\" \
    KdfIterations=\"1000\" FullFileEncryption=\"false\" \
    Protected=\"AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA\"";

pub fn content(items: &[Item]) -> String {
    let mut content = String::new();
    for item in items {
        item.write(&mut content);
    }
    content
}

pub fn xml_of(version: &str, items: &[Item]) -> String {
    xml_with(version, PLAIN, &content(items))
}

pub fn xml(items: &[Item]) -> String {
    xml_of("2.9", items)
}
