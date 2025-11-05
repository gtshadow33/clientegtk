use gtk4::prelude::*;
use gtk4::{Application, ApplicationWindow, Box as GtkBox, Button, Entry, Orientation, ScrolledWindow, TextBuffer, TextView};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::mpsc;
use std::thread;
use glib::clone;

#[tokio::main]
async fn main() {
    let app = Application::builder()
        .application_id("com.example.tcpclientgtk")
        .build();

    app.connect_activate(|app| build_ui(app));
    app.run();
}

fn build_ui(app: &Application) {
    let window = ApplicationWindow::builder()
        .application(app)
        .title("Cliente TCP Simple")
        .default_width(400)
        .default_height(300)
        .build();

    let vbox = GtkBox::new(Orientation::Vertical, 5);
    let text_view = TextView::new();
    text_view.set_editable(false);
    let buffer = text_view.buffer();
    let scroll = ScrolledWindow::builder().child(&text_view).vexpand(true).build();

    let entry = Entry::new();
    entry.set_placeholder_text(Some("Escribe un mensaje..."));
    let send_button = Button::with_label("Enviar");

    let hbox = GtkBox::new(Orientation::Horizontal, 5);
    hbox.append(&entry);
    hbox.append(&send_button);

    vbox.append(&scroll);
    vbox.append(&hbox);
    window.set_child(Some(&vbox));
    window.show();

    // Canal de comunicación entre UI y hilo de red
    let (tx_ui, mut rx_ui) = mpsc::unbounded_channel::<String>();
    let (tx_net, rx_net) = mpsc::unbounded_channel::<String>();

   
        // Mostrar mensajes en el TextView (sin usar clone!)
    let buffer_clone = buffer.clone();
    glib::spawn_future_local(async move {
        while let Some(msg) = rx_ui.recv().await {
            let mut end = buffer_clone.end_iter();
            buffer_clone.insert(&mut end, &format!("{}\n", msg));
        }
    });


    // Conexión TCP en otro hilo
    thread::spawn(move || {
        let rt = tokio::runtime::Runtime::new().unwrap();
        rt.block_on(async move {
            match TcpStream::connect("127.0.0.1:6142").await {
                Ok(stream) => {
                    let _ = tx_ui.send("✅ Conectado al servidor".into());
                    let (reader, mut writer) = stream.into_split();
                    let mut reader = BufReader::new(reader);
                    let mut line = String::new();

                    let mut rx_net = rx_net;

                    loop {
                        tokio::select! {
                            // Recibir del servidor
                            result = reader.read_line(&mut line) => {
                                if let Ok(0) = result {
                                    let _ = tx_ui.send("⚠️ Conexión cerrada".into());
                                    break;
                                }
                                let _ = tx_ui.send(format!("Servidor: {}", line.trim()));
                                line.clear();
                            }

                            // Enviar desde la UI
                            Some(msg) = rx_net.recv() => {
                                if writer.write_all(msg.as_bytes()).await.is_err() {
                                    let _ = tx_ui.send("❌ Error enviando mensaje".into());
                                    break;
                                }
                                let _ = writer.write_all(b"\n").await;
                            }
                        }
                    }
                }
                Err(e) => {
                    let _ = tx_ui.send(format!("❌ Error conectando: {}", e));
                }
            }
        });
    });

    // Botón de enviar
    let tx_net_clone = tx_net.clone();
    send_button.connect_clicked(move |_| {
        if let Some(text) = entry.text().as_str().strip_prefix("") {
            if !text.is_empty() {
                let _ = tx_net_clone.send(text.to_string());
                entry.set_text("");
            }
        }
    });
}
