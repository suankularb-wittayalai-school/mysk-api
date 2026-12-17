use actix_web::web::ServiceConfig;
use mysk_lib::models::{person::Person, student::Student};

pub mod create_student_contacts;
pub mod modify_student;
pub mod query_student_details;
pub mod query_students;
pub mod query_students_cheer_practice_attendance;
pub mod query_students_club_quota;

/// Returns the `Person` of a Student when the Student was fetched at a level
/// that includes person details (`Default` or `Detailed`).
pub(crate) fn student_person_mut(student: &mut Student) -> Option<&mut Person> {
    match student {
        Student::Default(inner, _) | Student::Detailed(inner, _) => Some(&mut inner.person),
        _ => None,
    }
}

pub fn config(cfg: &mut ServiceConfig) {
    cfg.service(create_student_contacts::create_student_contacts)
        .service(modify_student::modify_student)
        .service(query_student_details::query_student_details)
        .service(query_students::query_students)
        .service(
            query_students_cheer_practice_attendance::query_students_cheer_practice_attendances,
        )
        .service(query_students_club_quota::query_students_club_quota);
}
