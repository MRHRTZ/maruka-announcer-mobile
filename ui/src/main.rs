mod app;
mod bridge;
mod store;
mod views;

fn main() {
    console_error_panic_hook::set_once();
    leptos::mount::mount_to_body(views::Root);
}
