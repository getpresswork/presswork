//! Waits for the graphics library, which loads each new picture on its own thread.

use std::time::Duration;

use iced::Task;
use iced::widget::image::Handle;
use iced_runtime::image::allocate;

/// The library can report only when the pictures are ready for the main window. A second
/// window loads them at the same time, and this time is for that window.
const SECOND_WINDOW: Duration = Duration::from_millis(500);

/// Ends when the windows can show the pictures. On a busy computer, this can take seconds.
#[must_use = "a task does nothing until the runtime gets it"]
pub fn loaded(pictures: impl IntoIterator<Item = Handle>) -> Task<()> {
    Task::batch(pictures.into_iter().map(allocate))
        .collect()
        .then(|_| {
            Task::perform(
                async { tokio::time::sleep(SECOND_WINDOW).await },
                std::convert::identity,
            )
        })
}

#[cfg(test)]
mod tests {
    use std::task::{Context, Poll, Waker};

    use iced::futures::StreamExt;
    use iced_runtime::image::{self, Error};
    use iced_runtime::{Action, task};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_picture_that_loads_slowly_has_all_the_time_it_needs() {
        let picture = Handle::from_rgba(1, 1, vec![0; 4]);
        let mut actions = task::into_stream(loaded([picture.clone()])).unwrap();
        let Some(Action::Image(image::Action::Allocate(asked, answer))) = actions.next().await
        else {
            panic!("the task does not ask for the picture");
        };
        assert_eq!(asked.id(), picture.id());

        tokio::time::advance(20 * SECOND_WINDOW).await;
        let early = actions.poll_next_unpin(&mut Context::from_waker(Waker::noop()));
        assert!(matches!(early, Poll::Pending));

        answer.send(Err(Error::OutOfMemory)).unwrap();
        assert!(matches!(actions.next().await, Some(Action::Output(()))));
    }

    #[tokio::test(start_paused = true)]
    async fn a_closed_window_does_not_stop_the_wait_for_ever() {
        let mut actions = task::into_stream(loaded([Handle::from_rgba(1, 1, vec![0; 4])])).unwrap();

        drop(actions.next().await);

        assert!(matches!(actions.next().await, Some(Action::Output(()))));
    }
}
