use crate::{
    AppState,
    extractors::{api_key::ApiKeyHeader, logged_in::LoggedIn},
};
use actix_web::{HttpResponse, Responder, get, web::Data};
use mysk_lib::{
    common::{
        requests::{EmptyRequestData, RequestType},
        response::{MetadataType, ResponseType},
    },
    models::student::{
        Student,
        request::{queryable::QueryableStudent, sortable::SortableStudent},
    },
    permissions::Authorizer,
    prelude::*,
};

#[get("")]
pub async fn query_students(
    data: Data<AppState>,
    _: ApiKeyHeader,
    LoggedIn(user): LoggedIn,
    RequestType {
        pagination,
        filter,
        sort,
        fetch_level,
        descendant_fetch_level,
        ..
    }: RequestType<EmptyRequestData, QueryableStudent, SortableStudent>,
) -> Result<impl Responder> {
    let pool = &data.db;
    let authorizer = Authorizer::new(&user, "/students".to_string());

    let (mut students, pagination) = Student::query(
        pool,
        fetch_level,
        descendant_fetch_level,
        filter,
        sort,
        pagination,
        &authorizer,
    )
    .await?;

    for student in &mut students {
        if let Some(person) = super::student_person_mut(student) {
            person.profile = data
                .storage
                .sign_profile(person.profile_path.as_deref())
                .await;
        }
    }

    let response = ResponseType::new(students, Some(MetadataType::new(Some(pagination))));

    Ok(HttpResponse::Ok().json(response))
}
