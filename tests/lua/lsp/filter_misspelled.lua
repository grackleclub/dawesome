-- expect: undefined-field
return daw.scene({
	effects = { daw.filter.lowpas({ cutoff = 2000 }) },
})
